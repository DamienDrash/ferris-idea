//! Code completion in the workbench: basic, smart and SQL completion, snippets, name suggestions and
//! the lookup popup. Moved out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use crate::semantics::{Annotated, Role, Semantics};
use ferris_idea_i18n::t;

/// Height of a row of the list.
const COMPLETION_ROW_HEIGHT: f32 = 22.;

impl WorkbenchView {
    /// Asks the language server for completions at the caret on the editor's current text and shows
    /// them under the caret (`CodeCompletion`, Ctrl+Space; SPEC-0072 behaviour 1).
    /// With `auto` (opened by typing, behaviour 8) the status bar stays quiet.
    pub(super) fn start_completion(
        &mut self,
        auto: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_completion_of(auto, completion_model::Shown::All, window, cx);
    }

    /// [`Self::start_completion`]; `shown` keeps only the suggestions of type names
    /// (`ClassNameCompletion`, SPEC-0072 v13 behaviour 48) or the live templates
    /// (`InsertLiveTemplate`, v14 behaviour 50).
    pub(super) fn start_completion_of(
        &mut self,
        auto: bool,
        shown: completion_model::Shown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let Some(path) = self.active_path() else {
            return;
        };
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("sql"))
        {
            self.start_sql_completion(auto, editor, path, window, cx);
            return;
        }
        if let Some(system) = ferris_idea_nosql::System::of_console(&path) {
            self.start_store_completion(auto, editor, path, system, cx);
            return;
        }
        // Plugins' completion contributors add to the language's items, or stand alone in files
        // without a language server (SPEC-0210 behaviours 1–2).
        let language = ferris_idea_languages::LanguageId::detect(&path);
        // A document on another machine asks the host's language server (SPEC-0318 behaviour 11);
        // the window's plugins do not see host text. Items that came through a backend cannot be
        // resolved any more, so a `local://` folder asks here (`SPEC-0317` v26 detail 31).
        let remote = self.host_ask(&path);
        let jobs = if remote.is_some() {
            Vec::new()
        } else {
            self.plugin_extensions(ferris_idea_plugins::ActionKind::Complete, &path)
        };
        // Configuration files of the bean model complete their keys without a language server
        // (SPEC-0115 v7 behaviour 19).
        let config =
            remote.is_none() && ferris_idea_languages::config_completion::is_config_path(&path);
        if language.is_none() && jobs.is_empty() && !config {
            return;
        }
        let (text, caret, line, column, line_text) = {
            let e = editor.read(cx);
            let s = e.status();
            let line_text = e
                .state
                .buffer
                .line(s.line - 1)
                .unwrap_or_default()
                .trim_end_matches(['\n', '\r'])
                .to_owned();
            (
                e.state.buffer.text(),
                e.caret(),
                s.line - 1,
                s.column - 1,
                line_text,
            )
        };
        // In a `class` or `id` value of an HTML file the typed name reaches back to the start of
        // the word, `-` included (SPEC-0072 v15 behaviour 52).
        let word_start = language
            .filter(|l| *l == ferris_idea_languages::LanguageId::Html)
            .and_then(|_| {
                ferris_idea_languages::html_css::value_word(&text, line as u64, column as u64)
            })
            .map(|start| (start as usize).min(column))
            .unwrap_or_else(|| completion_model::word_start(&line_text, column));
        let start = caret - (column - word_start);
        let asked_revision = editor.read(cx).revision();
        let asked_editor = editor.clone();
        let asked_len = text.len();
        let root = self.root.clone();
        let file = path.clone();
        let plugin_context = ferris_idea_plugins::CompleteContext {
            path: path
                .strip_prefix(&self.root)
                .unwrap_or(&path)
                .to_string_lossy()
                .into_owned(),
            language: language.map(|l| l.lsp_id().to_owned()),
            text: text.clone(),
            offset: caret,
            prefix: line_text
                .chars()
                .skip(word_start)
                .take(column - word_start)
                .collect(),
        };
        if !auto {
            self.status = Some(t!("e3-completing"));
            cx.notify();
        }
        cx.spawn_in(window, async move |this, cx| {
            let (found, failed) = cx
                .background_spawn(async move {
                    let ask = |text: &str, column: usize| {
                        if let Some(remote) = &remote {
                            // The host answers on its own text, which the window's edits reach
                            // before the question (behaviour 4).
                            return if text.len() == asked_len {
                                remote.complete(line, column, COMPLETION_LIMIT)
                            } else {
                                None
                            };
                        }
                        tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .ok()
                            .and_then(|rt| {
                                rt.block_on(ferris_idea_languages::insight::complete_in(
                                    &root,
                                    &file,
                                    Some(text),
                                    line as u64,
                                    column as u64,
                                    COMPLETION_LIMIT,
                                    std::time::Duration::from_secs(30),
                                ))
                                .ok()
                            })
                    };
                    let mut found = if language.is_some() || config {
                        let first = ask(&text, column);
                        // Nothing for a typed name after a member access: ask without the name
                        // and narrow here, so `.sout` finds a postfix template the server calls
                        // `sysout` (SPEC-0072 v7 behaviour 24).
                        if first.as_ref().is_some_and(Vec::is_empty)
                            && column > word_start
                            && line_text
                                .chars()
                                .nth(word_start.wrapping_sub(1))
                                .is_some_and(|c| c == '.')
                        {
                            let cut = caret - (column - word_start);
                            let retry: String = text
                                .chars()
                                .take(cut)
                                .chain(text.chars().skip(caret))
                                .collect();
                            ask(&retry, word_start)
                        } else {
                            first
                        }
                    } else {
                        None
                    };
                    let mut failed = Vec::new();
                    // Not by themselves on a file a plugin could not read (SPEC-0156 v4
                    // behaviour 12).
                    let jobs = if jobs.is_empty()
                        || ferris_idea_plugins::guarded(&root, &file).is_none()
                    {
                        jobs
                    } else {
                        Vec::new()
                    };
                    for (plugin, id, access) in jobs {
                        match plugin.run_complete(&id, &plugin_context, access) {
                            Ok(items) => {
                                found
                                    .get_or_insert_with(Vec::new)
                                    .extend(items.into_iter().map(|i| {
                                        ferris_idea_languages::insight::CompletionItem {
                                            insert: i.insert.unwrap_or_else(|| i.label.clone()),
                                            label: i.label,
                                            kind: Some("plugin".into()),
                                            detail: Some(match i.detail {
                                                Some(d) => {
                                                    format!("{} · {d}", plugin.manifest.name)
                                                }
                                                None => plugin.manifest.name.clone(),
                                            }),
                                            ..Default::default()
                                        }
                                    }))
                            }
                            Err(e) => failed.push(e.to_string()),
                        }
                    }
                    (found, failed)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.completions_answered += 1;
                // An automatic answer for a text typed on meanwhile (a slow first answer while
                // the server starts, SPEC-0072 v9 behaviour 36) is dropped and asked again for
                // the text now, unless a list is open.
                if auto && asked_editor.read(cx).revision() != asked_revision {
                    let e = asked_editor.read(cx);
                    let caret = e.caret();
                    let still_the_word = caret >= start
                        && e.state
                            .buffer
                            .slice(start..caret)
                            .is_ok_and(|w| w.chars().all(|ch| ch.is_alphanumeric() || ch == '_'));
                    if !still_the_word || found.as_ref().is_none_or(Vec::is_empty) {
                        if this.completion.is_none() {
                            this.auto_complete(window, cx);
                        }
                        return;
                    }
                }
                match shown {
                    completion_model::Shown::Classes => {
                        this.show_class_names(path, start, found, cx);
                        return;
                    }
                    completion_model::Shown::Templates => {
                        this.show_live_templates(path, start, found, cx);
                        return;
                    }
                    completion_model::Shown::All => {}
                }
                this.show_completion(auto, path, start, found, cx);
                if let (false, Some(e)) = (auto, failed.first()) {
                    this.status = Some(e.clone());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Opens the list with `found` items for the identifier starting at `start` (behaviour 1).
    pub(super) fn show_completion(
        &mut self,
        auto: bool,
        path: PathBuf,
        start: usize,
        found: Option<Vec<ferris_idea_languages::insight::CompletionItem>>,
        cx: &mut Context<Self>,
    ) {
        self.show_completion_with(auto, path, start, found, None, None, cx);
    }

    /// Like [`Self::show_completion`], for name suggestions at a placeholder whose text is
    /// `initial` (SPEC-0072 v8 behaviour 32) or a smart list of the `expected` type (behaviour 26).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show_completion_with(
        &mut self,
        auto: bool,
        path: PathBuf,
        start: usize,
        found: Option<Vec<ferris_idea_languages::insight::CompletionItem>>,
        initial: Option<String>,
        expected: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if !auto {
            self.status = None;
        }
        let Some(items) = found.filter(|i| !i.is_empty()) else {
            if !auto {
                self.status = Some(t!("e3-no-suggestions"));
            }
            cx.notify();
            return;
        };
        // A list opened meanwhile (by hand or by later typing) stays.
        if auto && self.completion.is_some() {
            return;
        }
        let Some(editor) = self.active_editor() else {
            return;
        };
        let opened_with = {
            let e = editor.read(cx);
            let caret = e.caret();
            (caret >= start)
                .then(|| e.state.buffer.slice(start..caret).ok())
                .flatten()
                .unwrap_or_default()
        };
        // Class names or ids in an HTML value (SPEC-0072 v15 behaviour 52).
        let css_names = ferris_idea_languages::html_css::is_html(&path) && {
            let e = editor.read(cx);
            let s = e.status();
            ferris_idea_languages::html_css::value_word(
                &e.state.buffer.text(),
                (s.line - 1) as u64,
                (s.column - 1) as u64,
            )
            .is_some()
        };
        let watch = cx.observe(&editor, |this, _, cx| this.refilter_completion(cx));
        self.completion = Some(Completion {
            path,
            items,
            shown: Vec::new(),
            selected: 0,
            start,
            prefix: String::new(),
            docs: HashMap::new(),
            initial,
            expected,
            details_asked: Default::default(),
            origins_asked: false,
            opened_with,
            css_names,
            first: 0,
            wheel: 0.,
            _watch: watch,
        });
        self.refilter_completion(cx);
    }

    /// Smart type completion (`SmartTypeCompletion`, Ctrl+Shift+Space; SPEC-0072 v8 behaviours
    /// 25–26): asks for the type expected at the caret and lists only suggestions of that type,
    /// naming the type in the hint line.
    pub(super) fn start_smart_completion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let Some(path) = self.active_path() else {
            return;
        };
        if ferris_idea_languages::LanguageId::detect(&path).is_none()
            || path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("sql"))
        {
            self.start_completion(false, window, cx);
            return;
        }
        let (text, caret, line, column, line_text) = {
            let e = editor.read(cx);
            let s = e.status();
            let line_text = e
                .state
                .buffer
                .line(s.line - 1)
                .unwrap_or_default()
                .trim_end_matches(['\n', '\r'])
                .to_owned();
            (
                e.state.buffer.text(),
                e.caret(),
                s.line - 1,
                s.column - 1,
                line_text,
            )
        };
        let start = caret - (column - completion_model::word_start(&line_text, column));
        let root = self.root.clone();
        let file = path.clone();
        self.status = Some(t!("e3-completing"));
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(ferris_idea_languages::smart::smart_complete_in(
                        &root,
                        &file,
                        &text,
                        line as u64,
                        column as u64,
                        COMPLETION_LIMIT,
                        std::time::Duration::from_secs(30),
                    ))
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                match found {
                    Ok(r) if r.expected.is_empty() => {
                        this.status = Some(t!("e3-no-expected-type"));
                    }
                    Ok(r) if r.items.is_empty() => {
                        this.status = Some(t!(
                            "e3-no-suggestions-type",
                            type_name = r.expected.join(" | ")
                        ));
                    }
                    Ok(r) => {
                        this.status = None;
                        this.completion = None;
                        let expected = r.expected.join(" | ");
                        this.show_completion_with(
                            false,
                            path,
                            start,
                            Some(r.items),
                            None,
                            Some(expected),
                            cx,
                        );
                    }
                    Err(e) => this.status = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Resolves the shown rows that came without signature, type and detail, once per item, in
    /// one server question, and fills in signature, type and documentation (SPEC-0072 v8
    /// behaviour 28: typescript-language-server and pyright give them only on resolve).
    pub(super) fn resolve_completion_details(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.completion.as_mut() else {
            return;
        };
        if c.initial.is_some() || ferris_idea_languages::LanguageId::detect(&c.path).is_none() {
            return;
        }
        let first = c.selected.saturating_sub(9);
        let asked = &mut c.details_asked;
        let wanted: Vec<ferris_idea_languages::insight::CompletionItem> = c
            .shown
            .iter()
            .skip(first)
            .take(10)
            .filter(|i| {
                i.raw.is_some()
                    && i.label_detail.is_none()
                    && i.description.is_none()
                    && i.detail.is_none()
                    && !matches!(i.kind.as_deref(), Some("keyword" | "snippet" | "text"))
            })
            .filter(|i| asked.insert(completion_key(i)))
            .cloned()
            .collect();
        if wanted.is_empty() {
            return;
        }
        let path = c.path.clone();
        let Some(text) = self
            .editors
            .get(&path)
            .map(|e| e.read(cx).state.buffer.text())
        else {
            return;
        };
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .ok()?;
                    rt.block_on(ferris_idea_languages::insight::resolve_details_in(
                        &root,
                        &path,
                        Some(&text),
                        &wanted,
                        std::time::Duration::from_secs(10),
                    ))
                    .ok()
                    .map(|r| (wanted, r))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let (Some((asked, resolved)), Some(c)) = (found, this.completion.as_mut()) else {
                    return;
                };
                for (item, r) in asked.iter().zip(resolved) {
                    let Some(r) = r else {
                        continue;
                    };
                    let key = completion_key(item);
                    for list in [&mut c.items, &mut c.shown] {
                        for it in list
                            .iter_mut()
                            .filter(|it| it.raw == item.raw && completion_key(it) == key)
                        {
                            if let Some(d) = &r.detail {
                                let (signature, ty) =
                                    ferris_idea_languages::script_completion::detail_parts(
                                        &it.label, d,
                                    );
                                it.label_detail = it.label_detail.take().or(signature);
                                it.description = it.description.take().or(ty);
                                it.detail = Some(d.clone());
                                completion_model::caret_after_empty_call(it);
                            }
                            it.documentation = it.documentation.take().or(r.documentation.clone());
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks once per list, in the background, for the classes the members of a Python list come
    /// from and fills them into the rows (SPEC-0072 v10 behaviours 44–45). The list is shown and
    /// narrowed without waiting for the answer.
    pub(super) fn resolve_completion_origins(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.completion.as_ref() else {
            return;
        };
        let (path, start) = (c.path.clone(), c.start);
        if c.origins_asked
            || c.initial.is_some()
            || ferris_idea_languages::LanguageId::detect(&path)
                != Some(ferris_idea_languages::LanguageId::Python)
            // Read in this project's files (`SPEC-0317` v26 detail 31).
            || self.files_elsewhere()
        {
            return;
        }
        let Some(editor) = self.editors.get(&path) else {
            return;
        };
        let (text, line, column, line_text) = {
            let e = editor.read(cx);
            let s = e.status();
            let line_text = e.state.buffer.line(s.line - 1).unwrap_or_default();
            (e.state.buffer.text(), s.line - 1, s.column - 1, line_text)
        };
        if let Some(c) = self.completion.as_mut() {
            c.origins_asked = true;
        }
        // Only a member access after a name has an origin; nothing is asked otherwise.
        if ferris_idea_languages::python_origin::receiver_end(&line_text, column).is_none() {
            return;
        }
        let root = self.root.clone();
        let asked = path.clone();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .ok()?;
                    rt.block_on(ferris_idea_languages::python_origin::member_origins_in(
                        &root,
                        &path,
                        Some(&text),
                        line as u64,
                        column as u64,
                        std::time::Duration::from_secs(10),
                    ))
                    .ok()
                    .flatten()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let (Some(hierarchy), Some(c)) = (found, this.completion.as_mut()) else {
                    return;
                };
                // A list opened meanwhile for another place asks for itself.
                if c.path != asked || c.start != start {
                    return;
                }
                ferris_idea_languages::python_origin::set_origins(&hierarchy, &mut c.items);
                ferris_idea_languages::python_origin::set_origins(&hierarchy, &mut c.shown);
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens the list of suggested names when the tab stop at `ranges` of `path` names a new
    /// variable (SPEC-0072 v8 behaviour 32).
    pub(super) fn suggest_names_at_stop(
        &mut self,
        path: &Path,
        ranges: &[std::ops::Range<usize>],
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editors.get(path).cloned() else {
            return;
        };
        let (text, caret) = {
            let e = editor.read(cx);
            (e.state.buffer.text(), e.caret())
        };
        let Some(first) = ranges.iter().min_by_key(|r| r.start).cloned() else {
            return;
        };
        let Some(stop) = completion_model::name_stop(&text, &first) else {
            return;
        };
        let current: String = text.chars().skip(first.start).take(first.len()).collect();
        let names = completion_model::stop_names(&stop, &current);
        if names.len() < 2 {
            return;
        }
        // The list goes to the place of the primary caret.
        let start = ranges
            .iter()
            .find(|r| r.end == caret || r.start == caret)
            .map_or(first.start, |r| r.start);
        let items = names
            .into_iter()
            .enumerate()
            .map(|(i, n)| ferris_idea_languages::insight::CompletionItem {
                label: n.clone(),
                insert: n,
                kind: Some("variable".into()),
                sort_text: Some(format!("{i:04}")),
                ..Default::default()
            })
            .collect();
        self.completion = None;
        self.show_completion_with(
            true,
            path.to_path_buf(),
            start,
            Some(items),
            Some(current),
            None,
            cx,
        );
    }

    /// Puts the chosen name in every place of the tab stop the name list belongs to and keeps the
    /// stop selected, so Tab goes on to the next stop (SPEC-0072 v8 behaviour 32).
    pub(super) fn accept_name(&mut self, c: Completion, name: String, cx: &mut Context<Self>) {
        let Some(editor) = self.editors.get(&c.path).cloned() else {
            return;
        };
        editor.update(cx, |e, cx| {
            let typed = e.caret().saturating_sub(c.start);
            let mut edits: Vec<(std::ops::Range<usize>, String)> = e
                .state
                .carets
                .carets()
                .iter()
                .map(|k| {
                    let (lo, hi) = (k.anchor.min(k.head), k.anchor.max(k.head));
                    let lo = if lo == hi {
                        hi.saturating_sub(typed)
                    } else {
                        lo
                    };
                    (lo..hi, name.clone())
                })
                .collect();
            edits.sort_by_key(|(r, _)| r.start);
            let n = name.chars().count();
            let mut shift = 0isize;
            let ranges: Vec<std::ops::Range<usize>> = edits
                .iter()
                .map(|(r, _)| {
                    let start = (r.start as isize + shift) as usize;
                    shift += n as isize - r.len() as isize;
                    start..start + n
                })
                .collect();
            e.replace_ranges(&edits, cx);
            e.select_ranges(&ranges, cx);
        });
        cx.notify();
    }

    /// Asks the server in the background for the documentation of the selected suggestion when the
    /// list did not bring it, once per item (SPEC-0072 v5 behaviour 13).
    pub(super) fn resolve_completion_doc(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.completion.as_mut() else {
            return;
        };
        let Some(item) = c.shown.get(c.selected).cloned() else {
            return;
        };
        let key = completion_key(&item);
        if c.docs.contains_key(&key) {
            return;
        }
        if let Some(d) = &item.documentation {
            c.docs.insert(key, Some(d.clone()));
            return;
        }
        c.docs.insert(key.clone(), None);
        if item.raw.is_none() || ferris_idea_languages::LanguageId::detect(&c.path).is_none() {
            return;
        }
        let path = c.path.clone();
        let Some(text) = self
            .editors
            .get(&path)
            .map(|e| e.read(cx).state.buffer.text())
        else {
            return;
        };
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .ok()?;
                    rt.block_on(ferris_idea_languages::insight::resolve_completion_in(
                        &root,
                        &path,
                        Some(&text),
                        &item,
                        std::time::Duration::from_secs(10),
                    ))
                    .ok()
                    .flatten()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let (Some(doc), Some(c)) = (found, this.completion.as_mut()) {
                    c.docs.insert(key, Some(doc));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Completion in a `.sql` file from the schema of the console's connection: tables, views, the
    /// columns of the tables in the statement, and keywords (SPEC-0093 v2 behaviour 8).
    pub(super) fn start_sql_completion(
        &mut self,
        auto: bool,
        editor: Entity<EditorView>,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = self.console_connection(cx) else {
            if !auto {
                self.status = Some(t!("e3-choose-connection"));
                cx.notify();
            }
            return;
        };
        let (text, caret, column, line_text) = {
            let e = editor.read(cx);
            let s = e.status();
            let line_text = e
                .state
                .buffer
                .line(s.line - 1)
                .unwrap_or_default()
                .trim_end_matches(['\n', '\r'])
                .to_owned();
            (e.state.buffer.text(), e.caret(), s.column - 1, line_text)
        };
        let start = caret - (column - completion_model::word_start(&line_text, column));
        let cursor = text
            .char_indices()
            .nth(caret)
            .map_or(text.len(), |(b, _)| b);
        let cached = self.sql_schemas.get(&profile.id).cloned();
        let catalog = self
            .sql_catalogs
            .get(&profile.id)
            .cloned()
            .unwrap_or_default();
        let check =
            crate::sql_editor_model::needs_check(catalog.checked, std::time::Instant::now());
        let read_at = self.sql_schema_generations.of(&profile.id);
        cx.spawn_in(window, async move |this, cx| {
            let id = profile.id.clone();
            let dialect = profile.dialect;
            let system = profile.system.clone();
            let asked = text.clone();
            let refreshed = cx
                .background_spawn(async move {
                    refresh_catalog(&profile, cached, catalog, check, &asked, cursor)
                })
                .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                let found = refreshed.map(|(tables, catalog)| {
                    let others = catalog.others.clone().unwrap_or_default();
                    let items = ferris_idea_database::complete_for(
                        &text,
                        cursor,
                        dialect,
                        system.as_deref(),
                        &tables,
                        &others,
                        catalog.schema.as_deref(),
                    )
                    .into_iter()
                    .enumerate()
                    .map(|(i, c)| ferris_idea_languages::insight::CompletionItem {
                        label: c.label,
                        // Join clauses keep their place before the plain tables (SPEC-0014 v3
                        // behaviour 14): items with a ranking key come first in the list.
                        sort_text: (c.kind == ferris_idea_database::CandidateKind::Join)
                            .then(|| format!("{i:04}")),
                        kind: Some(
                            match c.kind {
                                ferris_idea_database::CandidateKind::Column => "column",
                                ferris_idea_database::CandidateKind::Table => "table",
                                ferris_idea_database::CandidateKind::View => "view",
                                ferris_idea_database::CandidateKind::Keyword => "keyword",
                                ferris_idea_database::CandidateKind::Schema => "schema",
                                ferris_idea_database::CandidateKind::Join => "join",
                            }
                            .into(),
                        ),
                        detail: (!c.detail.is_empty()).then_some(c.detail),
                        insert: c.insert_text,
                        ..Default::default()
                    })
                    .collect();
                    // Kept only when no refresh came in between (SPEC-0192 v3 behaviour 11).
                    if this.sql_schema_generations.is_current(&id, read_at) {
                        this.sql_schemas.insert(id.clone(), tables);
                        this.sql_catalogs.insert(id, catalog);
                    }
                    items
                });
                this.show_completion(auto, path, start, found, cx);
            });
        })
        .detach();
    }

    /// Filters the list by the identifier typed since the completion started; closes it when the
    /// caret leaves that identifier (behaviours 2–3).
    pub(super) fn refilter_completion(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.completion.as_ref() else {
            return;
        };
        let active = self.active_path();
        let prefix = match (self.editors.get(&c.path), active == Some(c.path.clone())) {
            (Some(e), true) => {
                let e = e.read(cx);
                let caret = e.caret();
                (caret >= c.start)
                    .then(|| e.state.buffer.slice(c.start..caret).ok())
                    .flatten()
                    .filter(|p| match ferris_idea_nosql::System::of_console(&c.path) {
                        // Keys and field paths are no identifiers (SPEC-0310 behaviour 14).
                        Some(_) => !p.contains(char::is_whitespace),
                        None => completion_model::is_typed_name(p, c.css_names),
                    })
            }
            _ => None,
        };
        // A typed name that no longer extends the one the list opened with (the caret moved back
        // into the name and other letters were typed): the server filtered by the old name, so
        // the list closes and typing asks again (SPEC-0072 v9 behaviour 43).
        let stale = |p: &str| {
            let (p, opened) = (p.to_lowercase(), c.opened_with.to_lowercase());
            c.initial.is_none()
                && c.expected.is_none()
                && !p.starts_with(&opened)
                && !opened.starts_with(&p)
        };
        let Some(prefix) = prefix.filter(|p| !stale(p)) else {
            self.completion = None;
            cx.notify();
            return;
        };
        let shown = if c.initial.as_deref() == Some(prefix.as_str()) {
            c.items.clone()
        } else {
            completion_model::filter(&c.items, &prefix)
        };
        if shown.is_empty() {
            self.completion = None;
        } else if let Some(c) = self.completion.as_mut() {
            c.shown = shown;
            c.selected = c.selected.min(c.shown.len() - 1);
            c.first = completion_model::first_row(c.first, c.selected);
            c.prefix = prefix;
            self.resolve_completion_doc(cx);
            self.resolve_completion_details(cx);
            self.resolve_completion_origins(cx);
        }
        cx.notify();
    }

    /// Inserts the selected suggestion over the typed identifier (behaviour 4); with `replace` (Tab)
    /// also over the rest of the identifier after the caret (v5 behaviour 14).
    pub(super) fn accept_completion(&mut self, replace: bool, cx: &mut Context<Self>) {
        let Some(c) = self.completion.take() else {
            return;
        };
        let Some(item) = c.shown.get(c.selected).cloned() else {
            return;
        };
        if c.initial.is_some() {
            self.accept_name(c, item.insert, cx);
            return;
        }
        self.snippet = None;
        let Some(editor) = self.editors.get(&c.path).cloned() else {
            cx.notify();
            return;
        };
        let mut session = None;
        let mut first_stop = None;
        let mut asked = None;
        editor.update(cx, |e, cx| {
            let caret = e.caret();
            let buffer = &e.state.buffer;
            let before_text = buffer.text();
            let offset = |line: u64, ch: u64| {
                buffer
                    .position_to_offset(ferris_idea_editor::Position::new(
                        line as usize,
                        ch as usize,
                    ))
                    .ok()
            };
            // The server's range when it starts before the identifier: a postfix template covers
            // its expression (v7 behaviour 19).
            let start = item
                .edit_range
                .as_ref()
                .and_then(|r| offset(r.start_line, r.start_character))
                .filter(|s| *s <= c.start)
                .unwrap_or(c.start);
            let s = e.status();
            let line_text = buffer.line(s.line - 1).unwrap_or_default();
            let line_text = line_text.trim_end_matches(['\n', '\r']);
            let after: String = line_text.chars().skip(s.column - 1).collect();
            let rest = if replace {
                completion_model::identifier_rest(&after)
            } else {
                0
            };
            let end = caret.max(start) + rest;
            let indent: String = line_text
                .chars()
                .take_while(|ch| *ch == ' ' || *ch == '\t')
                .collect();
            let mut expanded = if item.snippet {
                completion_model::expand_snippet(&item.insert, &indent, e.indent_unit())
            } else {
                completion_model::Expanded {
                    text: completion_model::snippet_text(&item.insert),
                    stops: Vec::new(),
                }
            };
            // The declared name before its type (v8 behaviour 33); the server's stand-in name
            // for an element (`names2`) becomes the best suggestion (behaviour 32).
            completion_model::name_first(&mut expanded);
            for g in 0..expanded.stops.len() {
                let Some(r) = expanded.stops[g].first().cloned() else {
                    continue;
                };
                let Some(stop) = completion_model::name_stop(&expanded.text, &r) else {
                    continue;
                };
                let current: String = expanded.text.chars().skip(r.start).take(r.len()).collect();
                if completion_model::server_placeholder(&stop, &current)
                    && let Some(best) = completion_model::stop_names(&stop, &current)
                        .into_iter()
                        .next()
                {
                    completion_model::replace_stop(&mut expanded, g, &best);
                }
            }
            // Tab over a call that has its parentheses keeps them; the caret goes inside, or
            // after them for a call without parameters (v7 behaviour 22).
            let after_rest: String = after.chars().skip(rest).collect();
            let mut past_parens = None;
            let params = item.label_detail.as_deref().filter(|d| d.starts_with('('));
            if replace && after_rest.starts_with('(') && params.is_some() {
                // The server may have left its own parentheses out already.
                if let Some(k) = completion_model::own_arguments_start(&expanded.text) {
                    expanded.text = expanded.text.chars().take(k).collect();
                }
                expanded.stops.clear();
                past_parens = Some(if params == Some("()") && after_rest.starts_with("()") {
                    2
                } else {
                    1
                });
            }
            // At several carets the text goes in at every caret, without tab stops
            // (SPEC-0025 v5 behaviour 10): the selection, or as many chars before an empty caret
            // as were typed at the primary one, with Tab also the rest of the identifier.
            let primary = e.state.carets.primary();
            let typed = caret.saturating_sub(c.start);
            let others: Vec<std::ops::Range<usize>> = e
                .state
                .carets
                .carets()
                .iter()
                .filter(|k| (k.anchor, k.head) != (primary.anchor, primary.head))
                .map(|k| {
                    let p = buffer.offset_to_position(k.head).unwrap_or_default();
                    let line_start = k.head - p.column;
                    let rest = if replace && k.anchor == k.head {
                        let line = buffer.line(p.line).unwrap_or_default();
                        completion_model::identifier_rest(
                            &line.chars().skip(p.column).collect::<String>(),
                        )
                    } else {
                        0
                    };
                    completion_model::caret_range(k.anchor, k.head, typed, rest, line_start)
                })
                .filter(|r| r.end <= start || r.start >= end)
                .collect();
            if !others.is_empty() {
                expanded.stops.clear();
                past_parens = None;
            }
            let apart = |r: &std::ops::Range<usize>| {
                (r.end <= start || r.start >= end)
                    && others.iter().all(|o| r.end <= o.start || r.start >= o.end)
            };
            // Edits elsewhere (an import) in the same undo step (v7 behaviour 20).
            let mut edits: Vec<(std::ops::Range<usize>, String)> = item
                .additional_edits
                .iter()
                .filter_map(|a| {
                    let r = offset(a.range.start_line, a.range.start_character)?
                        ..offset(a.range.end_line, a.range.end_character)?;
                    apart(&r).then(|| (r, a.text.clone()))
                })
                .collect();
            let imports = edits.len();
            let before: isize = edits
                .iter()
                .filter(|(r, _)| r.end <= start)
                .map(|(r, t)| t.chars().count() as isize - r.len() as isize)
                .sum();
            edits.push((start..end, expanded.text.clone()));
            for r in &others {
                edits.push((r.clone(), expanded.text.clone()));
            }
            // Which edits put the suggestion in, after sorting.
            let mut tagged: Vec<(usize, (std::ops::Range<usize>, String))> =
                edits.into_iter().enumerate().collect();
            tagged.sort_by_key(|(_, (r, _))| r.start);
            let at_carets: Vec<bool> = tagged.iter().map(|(i, _)| *i >= imports).collect();
            let edits: Vec<(std::ops::Range<usize>, String)> =
                tagged.into_iter().map(|(_, e)| e).collect();
            asked = Some((before_text, start));
            e.replace_ranges(&edits, cx);
            if !others.is_empty() {
                let carets: Vec<ferris_idea_editor::Caret> = completion_model::ends_after(&edits)
                    .into_iter()
                    .zip(at_carets)
                    .filter(|(_, mine)| *mine)
                    .map(|(at, _)| ferris_idea_editor::Caret::at(at))
                    .collect();
                e.state.carets.moved_to(carets);
                // The late import of behaviour 20 needs a single caret.
                asked = None;
                cx.notify();
                return;
            }
            let at = (start as isize + before).max(0) as usize;
            let after_text = at + expanded.text.chars().count();
            if let Some(skip) = past_parens {
                e.select_range(after_text + skip..after_text + skip, cx);
            } else if expanded.stops.is_empty() {
                e.select_range(after_text..after_text, cx);
            } else {
                let groups: Vec<Vec<std::ops::Range<usize>>> = expanded
                    .stops
                    .iter()
                    .map(|g| g.iter().map(|r| r.start + at..r.end + at).collect())
                    .collect();
                e.select_ranges(&groups[0], cx);
                first_stop = Some(groups[0].clone());
                if groups.len() > 1 {
                    session = Some(SnippetSession {
                        path: c.path.clone(),
                        stops: groups,
                        len: e.state.buffer.len_chars(),
                        visited: Vec::new(),
                    });
                }
            }
        });
        self.snippet = session;
        if let Some(stop) = first_stop {
            self.suggest_names_at_stop(&c.path, &stop, cx);
        }
        // Servers that compute the import only for the chosen item (v7 behaviour 20); an item
        // that brought its additional edits (even none) is complete.
        if item
            .raw
            .as_ref()
            .is_some_and(|r| r.get("additionalTextEdits").is_none())
            && ferris_idea_languages::LanguageId::detect(&c.path).is_some()
            && let Some((before, start)) = asked
        {
            self.resolve_completion_edits(c.path.clone(), item, before, start, cx);
        }
        cx.notify();
    }

    /// Asks the server for the additional edits of an accepted suggestion and applies them, joined
    /// into the undo step of the insertion, keeping the caret and the snippet stops in place
    /// (SPEC-0072 v7 behaviour 20). The server is asked on `before`, the text it completed, and
    /// only edits before `start`, where the insertion began, are applied: that text is unchanged.
    pub(super) fn resolve_completion_edits(
        &mut self,
        path: PathBuf,
        item: ferris_idea_languages::insight::CompletionItem,
        before: String,
        start: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editors.get(&path).cloned() else {
            return;
        };
        let text = editor.read(cx).state.buffer.text();
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let asked = before;
            let file = path.clone();
            let found = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .ok()?;
                    rt.block_on(ferris_idea_languages::insight::resolve_completion_edits_in(
                        &root,
                        &file,
                        Some(&asked),
                        &item,
                        std::time::Duration::from_secs(10),
                    ))
                    .ok()
                })
                .await
                .unwrap_or_default();
            if found.is_empty() {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                let Some(editor) = this.editors.get(&path).cloned() else {
                    return;
                };
                let mut shifts: Vec<(usize, isize)> = Vec::new();
                editor.update(cx, |e, cx| {
                    // Only on the text the server saw.
                    if e.state.buffer.text() != text {
                        return;
                    }
                    let buffer = &e.state.buffer;
                    let mut edits: Vec<(std::ops::Range<usize>, String)> = found
                        .iter()
                        .filter_map(|a| {
                            let at = |line: u64, ch: u64| {
                                buffer
                                    .position_to_offset(ferris_idea_editor::Position::new(
                                        line as usize,
                                        ch as usize,
                                    ))
                                    .ok()
                            };
                            let r = at(a.range.start_line, a.range.start_character)?
                                ..at(a.range.end_line, a.range.end_character)?;
                            (r.end < start).then(|| (r, a.text.clone()))
                        })
                        .collect();
                    if edits.is_empty() {
                        return;
                    }
                    edits.sort_by_key(|(r, _)| r.start);
                    let caret = e.caret();
                    for (r, t) in &edits {
                        shifts.push((r.start, t.chars().count() as isize - r.len() as isize));
                    }
                    let moved = |p: usize| -> usize {
                        let d: isize = shifts.iter().filter(|(at, _)| *at <= p).map(|s| s.1).sum();
                        (p as isize + d).max(0) as usize
                    };
                    e.replace_ranges(&edits, cx);
                    e.state.buffer.join_last_steps();
                    let c = moved(caret);
                    e.select_range(c..c, cx);
                });
                if shifts.is_empty() {
                    return;
                }
                if let Some(sn) = this.snippet.as_mut().filter(|sn| sn.path == path) {
                    let moved = |p: usize| -> usize {
                        let d: isize = shifts.iter().filter(|(at, _)| *at <= p).map(|s| s.1).sum();
                        (p as isize + d).max(0) as usize
                    };
                    for group in &mut sn.stops {
                        for r in group.iter_mut() {
                            *r = moved(r.start)..moved(r.end);
                        }
                    }
                    sn.len = (sn.len as isize + shifts.iter().map(|s| s.1).sum::<isize>()) as usize;
                    if let (Some(first), Some(editor)) =
                        (sn.stops.first().cloned(), this.editors.get(&path).cloned())
                    {
                        editor.update(cx, |e, cx| e.select_ranges(&first, cx));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Tab or Enter in a snippet just inserted: selects its next tab stop (SPEC-0072 v7 behaviour
    /// 18). Returns `false`, ending the snippet, when the caret has left it or no stop is left, so
    /// the key does what it does otherwise.
    pub(super) fn next_snippet_stop(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(mut sn) = self.snippet.take() else {
            return false;
        };
        if self.active_path().as_ref() != Some(&sn.path) {
            return false;
        }
        let Some(editor) = self.editors.get(&sn.path).cloned() else {
            return false;
        };
        let (len, caret) = {
            let e = editor.read(cx);
            (e.state.buffer.len_chars(), e.caret())
        };
        let delta = len as isize - sn.len as isize;
        let current = sn.stops.remove(0);
        let all = current.iter().chain(sn.stops.iter().flatten());
        let low = all.clone().map(|r| r.start).min().unwrap_or(0);
        let high = all.map(|r| r.end).max().unwrap_or(0) as isize + delta.max(0);
        if caret < low || caret as isize > high || sn.stops.is_empty() {
            return false;
        }
        // Each place of the current stop grew by the same amount.
        let each = delta / current.len().max(1) as isize;
        let moved = |p: usize| -> usize {
            let before = current.iter().filter(|r| r.start < p).count() as isize;
            (p as isize + each * before).max(0) as usize
        };
        for group in sn.stops.iter_mut().chain(sn.visited.iter_mut()) {
            for r in group.iter_mut() {
                *r = moved(r.start)..moved(r.end);
            }
        }
        // The stop just left, with what was typed into it.
        let left: Vec<std::ops::Range<usize>> = current
            .iter()
            .map(|r| {
                let start = moved(r.start);
                start..start + (r.len() as isize + each).max(0) as usize
            })
            .collect();
        sn.visited.push(left);
        let next = sn.stops[0].clone();
        let path = sn.path.clone();
        editor.update(cx, |e, cx| e.select_ranges(&next, cx));
        // The last stop ends the template going forward; ⇧Tab can still go back from it.
        sn.len = len;
        self.snippet = Some(sn);
        self.suggest_names_at_stop(&path, &next, cx);
        cx.notify();
        true
    }

    /// ⇧Tab in a snippet just inserted: selects the tab stop visited before the current one
    /// (`PreviousTemplateVariable`, SPEC-0072 v14 behaviour 51). Returns `false` at the first
    /// stop or when the caret has left the snippet, so the key does what it does otherwise.
    pub(super) fn previous_snippet_stop(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(mut sn) = self.snippet.take() else {
            return false;
        };
        if self.active_path().as_ref() != Some(&sn.path) || sn.visited.is_empty() {
            self.snippet = Some(sn);
            return false;
        }
        let Some(editor) = self.editors.get(&sn.path).cloned() else {
            return false;
        };
        let (len, caret) = {
            let e = editor.read(cx);
            (e.state.buffer.len_chars(), e.caret())
        };
        let delta = len as isize - sn.len as isize;
        let Some(current) = sn.stops.first().cloned() else {
            return false;
        };
        let all = current
            .iter()
            .chain(sn.stops.iter().skip(1).flatten())
            .chain(sn.visited.iter().flatten());
        let low = all.clone().map(|r| r.start).min().unwrap_or(0);
        let high = all.map(|r| r.end).max().unwrap_or(0) as isize + delta.max(0);
        if caret < low || caret as isize > high {
            return false;
        }
        // What was typed into the current stop moves the places after it, as for Tab.
        let each = delta / current.len().max(1) as isize;
        let moved = |p: usize| -> usize {
            let before = current.iter().filter(|r| r.start < p).count() as isize;
            (p as isize + each * before).max(0) as usize
        };
        for group in sn.stops.iter_mut().skip(1).chain(sn.visited.iter_mut()) {
            for r in group.iter_mut() {
                *r = moved(r.start)..moved(r.end);
            }
        }
        sn.stops[0] = current
            .iter()
            .map(|r| {
                let start = moved(r.start);
                start..start + (r.len() as isize + each).max(0) as usize
            })
            .collect();
        let Some(back) = sn.visited.pop() else {
            return false;
        };
        sn.stops.insert(0, back.clone());
        editor.update(cx, |e, cx| e.select_ranges(&back, cx));
        sn.len = len;
        self.snippet = Some(sn);
        cx.notify();
        true
    }

    /// Whether the caret is inside the template being filled in (its places, those visited and
    /// those to come, with what was typed into the current one).
    pub(super) fn caret_in_snippet(&self, cx: &Context<Self>) -> bool {
        let Some(sn) = self.snippet.as_ref() else {
            return false;
        };
        if self.active_path().as_ref() != Some(&sn.path) {
            return false;
        }
        let Some(editor) = self.editors.get(&sn.path) else {
            return false;
        };
        let e = editor.read(cx);
        let delta = e.state.buffer.len_chars() as isize - sn.len as isize;
        let all = sn.stops.iter().chain(sn.visited.iter()).flatten();
        let low = all.clone().map(|r| r.start).min().unwrap_or(0);
        let high = all.map(|r| r.end).max().unwrap_or(0) as isize + delta.max(0);
        let caret = e.caret();
        caret >= low && caret as isize <= high
    }

    /// Keys for the completion list while it is shown: Up/Down, Enter/Tab, Escape (behaviour 5).
    pub(super) fn on_capture_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if crate::key_diagnostics::is_on() {
            self.begin_key_record(event, window, cx);
        }
        self.double_shift.key();
        self.double_control.key();
        // The drawn question (quit, closing a remote project) takes every key (SPEC-0261 v4
        // behaviour 5).
        if self.drawn_question_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        // An open context menu, name field or Delete confirmation takes its keys (SPEC-0275).
        if self.overlay_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        // The context menu key: the menu of what has the focus (SPEC-0275 v27 behaviour 50).
        if event.keystroke.key == "menu"
            && !event.keystroke.modifiers.modified()
            && self.open_focused_menu(window, cx)
        {
            cx.stop_propagation();
            return;
        }
        // The keys belong to the dialog that is open (SPEC-0275 behaviour 28e, SPEC-0388 1a).
        if self.dialog_takes_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        if self.hide_key(&event.keystroke, window, cx) {
            // not-shown: the key log
            crate::key_diagnostics::note_ran("HideActiveWindow", "tool window");
            cx.stop_propagation();
            return;
        }
        // A chord of the focused text input's own actions goes before the input's editing action
        // on the same chord: ⌃M in the commit message field (SPEC-0028 v6 behaviour 11b).
        if self.input_chord(event, window, cx) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // Escape closes the Go to family's popup also when the focus is not in it (SPEC-0069 v5
        // behaviour 10, OBS-0119 K1); with the focus in it the popup handles Escape itself.
        if event.keystroke.key == "escape"
            && let Some(popup) = self.goto.clone()
            && !popup.read(cx).focus(cx).contains_focused(window, cx)
            && self.close_popup(Popup::Goto)
        {
            // not-shown: the key log
            crate::key_diagnostics::note_ran("close popup", "workbench");
            self.focus_active(window, cx);
            cx.notify();
            cx.stop_propagation();
            return;
        }
        // Escape closes the documentation; any other key closes it and goes on (SPEC-0077
        // behaviour 3).
        if self.import_hint.is_some() && event.keystroke.key == "escape" {
            self.import_hint = None;
            cx.notify();
        }
        // SPEC-0093 v4 behaviour 15: Escape closes the query history.
        if event.keystroke.key == "escape" && self.close_popup(Popup::SqlHistory) {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if self.params.is_some() && event.keystroke.key == "escape" {
            self.params = None;
            // not-shown: the key log
            crate::key_diagnostics::note_ran("close parameter info", "workbench");
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if event.keystroke.key_char.as_deref() == Some("(")
            && !event.keystroke.modifiers.control
            && !event.keystroke.modifiers.platform
        {
            self.auto_params(window, cx);
        }
        let k = &event.keystroke;
        // In a `.sql` file the console's run key comes before the editor's Split Line on the same
        // key (SPEC-0093 behaviour 1).
        let console = Keystroke::from_platform(
            &k.key,
            k.modifiers.control,
            k.modifiers.alt,
            k.modifiers.shift,
            k.modifiers.platform,
        )
        .is_some_and(|s| {
            crate::keymaps::current()
                .actions_for(&s, None)
                .contains(&"Console.Execute.Multiline")
        });
        if console && self.execute_sql(window, cx) {
            // D12: running the statement closes the completion list and cancels one about to open.
            self.completion = None;
            self.auto_complete_seq += 1;
            // not-shown: the key log
            crate::key_diagnostics::note_ran("Console.Execute.Multiline", "workbench");
            cx.stop_propagation();
            return;
        }
        let k = &event.keystroke;
        // Also while a list is open: when the typed character closes it (a member access after
        // `os`, or a name that no longer fits the list) the new list opens by itself; an open
        // list that still fits stays (SPEC-0072 v9 behaviours 36 and 43). In a `.sql` file a space
        // may open the table list too (SPEC-0014 v3 behaviour 17).
        let sql_file = self
            .active_path()
            .is_some_and(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sql")));
        if !k.modifiers.control
            && !k.modifiers.platform
            && !k.modifiers.alt
            && k.key_char.as_deref().is_some_and(|t| {
                let mut chars = t.chars();
                matches!((chars.next(), chars.next()), (Some(c), None)
                    if c.is_alphanumeric()
                        || matches!(c, '_' | '.' | '>' | ':')
                        || (c == ' ' && sql_file))
            })
        {
            self.auto_complete(window, cx);
        }
        if self.doc.is_some() && !event.keystroke.key.is_empty() {
            self.doc = None;
            cx.notify();
            if event.keystroke.key == "escape" {
                // not-shown: the key log
                crate::key_diagnostics::note_ran("close documentation", "workbench");
                cx.stop_propagation();
                return;
            }
        }
        // The list of suggested names of a place belongs to the template (SPEC-0072 v19
        // behaviour 51): ⇧Tab and the keys that choose from it and go on are the template's.
        let name_list = self
            .completion
            .as_ref()
            .is_some_and(|c| c.initial.is_some());
        if self.snippet.is_some() && (self.completion.is_none() || name_list) {
            let k = &event.keystroke;
            if k.key == "escape" {
                if self.completion.is_none() {
                    self.snippet = None;
                }
            } else {
                // The keys of Next and Previous Template Variable in the keymap in use (Tab and
                // Enter, ⇧Tab; SPEC-0072 v14 behaviour 51).
                let keymap = crate::keymaps::current();
                let stroke = Keystroke::from_platform(
                    &k.key,
                    k.modifiers.control,
                    k.modifiers.alt,
                    k.modifiers.shift,
                    k.modifiers.platform,
                );
                let bound = |id: &str| {
                    stroke
                        .as_ref()
                        .is_some_and(|s| crate::keymap_actions::is_shortcut_of(&keymap, id, s))
                };
                let next = bound(completion_model::NEXT_TEMPLATE_VARIABLE);
                if next && name_list {
                    // The selected name goes into the place, then on to the next one in the
                    // same press (OBS-0086 K2).
                    self.accept_completion(false, cx);
                    self.next_snippet_stop(cx);
                    // not-shown: the key log
                    crate::key_diagnostics::note_ran("choose name, next snippet stop", "workbench");
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if next && self.next_snippet_stop(cx) {
                    // not-shown: the key log
                    crate::key_diagnostics::note_ran("next snippet stop", "workbench");
                    cx.stop_propagation();
                    return;
                }
                if bound(completion_model::PREVIOUS_TEMPLATE_VARIABLE) {
                    if name_list {
                        self.completion = None;
                        cx.notify();
                    }
                    // At the first place ⇧Tab stays there, no unindent (OBS-0086 K3).
                    if self.previous_snippet_stop(cx) || self.caret_in_snippet(cx) {
                        // not-shown: the key log
                        crate::key_diagnostics::note_ran("previous snippet stop", "workbench");
                        cx.stop_propagation();
                        return;
                    }
                }
            }
        }
        // While parameter info is shown, the keys of Next and Prev Parameter (Tab and ⇧Tab) go
        // from argument to argument; without a further argument, and while the completion
        // list is open, the key stays the editor's (SPEC-0080 v3 behaviour 7).
        if self.completion.is_none() && self.params.is_some() {
            let k = &event.keystroke;
            let keymap = crate::keymaps::current();
            let bound = Keystroke::from_platform(
                &k.key,
                k.modifiers.control,
                k.modifiers.alt,
                k.modifiers.shift,
                k.modifiers.platform,
            )
            .map(|s| keymap.actions_for(&s, None))
            .unwrap_or_default();
            if let Some(forward) = crate::keymap_actions::parameter_action(&bound)
                && self.step_parameter(forward, cx)
            {
                // not-shown: the key log
                crate::key_diagnostics::note_ran(
                    if forward {
                        crate::keymap_actions::NEXT_PARAMETER
                    } else {
                        crate::keymap_actions::PREV_PARAMETER
                    },
                    "workbench",
                );
                cx.stop_propagation();
                return;
            }
            // ⌥↑ and ⌥↓ choose the highlighted overload (SPEC-0080 v4 behaviour 8).
            if let Some(down) = crate::keymap_actions::overload_action(&bound)
                && self.switch_overload(down, cx)
            {
                // not-shown: the key log
                crate::key_diagnostics::note_ran(
                    if down {
                        crate::keymap_actions::OVERLOAD_DOWN
                    } else {
                        crate::keymap_actions::OVERLOAD_UP
                    },
                    "workbench",
                );
                cx.stop_propagation();
                return;
            }
        }
        // Tab out of a pair and a Python template expanded by Tab, where the keymap binds Tab to
        // them (SPEC-0056 v6 behaviour 22, SPEC-0072 v16 behaviour 53).
        if self.completion.is_none()
            && self.snippet.is_none()
            && event.keystroke.key == "tab"
            && self
                .active_editor()
                .is_some_and(|e| e.read(cx).focus().is_focused(window))
        {
            let k = &event.keystroke;
            let keymap = crate::keymaps::current();
            let bound = Keystroke::from_platform(
                &k.key,
                k.modifiers.control,
                k.modifiers.alt,
                k.modifiers.shift,
                k.modifiers.platform,
            )
            .map(|s| keymap.actions_for(&s, None))
            .unwrap_or_default();
            if self.tab_out_or_expand(&bound, cx) {
                cx.stop_propagation();
                cx.notify();
                return;
            }
        }
        let Some(open) = self.completion.as_ref() else {
            return;
        };
        let editor_focused = self
            .editors
            .get(&open.path)
            .is_some_and(|e| e.read(cx).focus().is_focused(window));
        let k = &event.keystroke;
        let modified =
            k.modifiers.control || k.modifiers.alt || k.modifiers.platform || k.modifiers.shift;
        // Inserting is a keymap action (SPEC-0072 v11 behaviour 47).
        let keymap = crate::keymaps::current();
        let bound = Keystroke::from_platform(
            &k.key,
            k.modifiers.control,
            k.modifiers.alt,
            k.modifiers.shift,
            k.modifiers.platform,
        )
        .map(|s| keymap.actions_for(&s, None))
        .unwrap_or_default();
        // A shown inline completion takes Tab before the list, and Escape hides both at once
        // (`SPEC-0157` v2 behaviour 4): the list opens as the person types, the suggestion half a
        // second later.
        let tab = bound.contains(&"EditorTab");
        if editor_focused
            && (tab || bound.contains(&"EditorEscape"))
            && let Some(editor) = self.editors.get(&open.path).cloned()
            && editor.read(cx).ghost().is_some()
        {
            self.completion = None;
            editor.update(cx, |e, cx| {
                if tab {
                    e.accept_ghost(cx);
                } else {
                    e.dismiss_ghost(cx);
                }
            });
            // not-shown: the key log
            crate::key_diagnostics::note_ran(
                if tab {
                    "accept inline completion" // not-shown: the key log
                } else {
                    "hide inline completion and list" // not-shown: the key log
                },
                "completion list", // not-shown: the key log
            );
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let Some(action) = completion_model::list_key(editor_focused, &k.key, modified, &bound)
        else {
            return;
        };
        use completion_model::ListKey;
        if action == ListKey::CloseAndPass {
            self.close_editor_popups();
            cx.notify();
            return;
        }
        // not-shown: the key log
        crate::key_diagnostics::note_ran(&format!("{action:?}"), "completion list");
        if let Some(c) = self.completion.as_mut() {
            let n = c.shown.len().max(1);
            match action {
                ListKey::Down => c.selected = (c.selected + 1) % n,
                ListKey::Up => c.selected = (c.selected + n - 1) % n,
                ListKey::Accept | ListKey::Replace => {
                    self.accept_completion(action == ListKey::Replace, cx);
                    // A call accepted with the caret in its parentheses shows its parameters
                    // (SPEC-0072 v9 behaviour 37, as after typing `(`; SPEC-0080).
                    self.auto_params(window, cx);
                }
                // SPEC-0072 v13 behaviour 49.
                ListKey::AcceptDot => {
                    self.accept_completion_with_dot(cx);
                }
                ListKey::Close | ListKey::CloseAndPass => self.completion = None,
            }
            if matches!(action, ListKey::Down | ListKey::Up) {
                if let Some(c) = self.completion.as_mut() {
                    c.first = completion_model::first_row(c.first, c.selected);
                }
                self.resolve_completion_doc(cx);
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// `EditorChooseLookupItem` and `EditorChooseLookupItemReplace` run by id: the selected
    /// suggestion of the shown list is inserted; false without a list (SPEC-0072 v11 behaviour
    /// 47).
    pub(super) fn choose_lookup_item(
        &mut self,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.completion.is_none() {
            return false;
        }
        self.accept_completion(replace, cx);
        self.auto_params(window, cx);
        cx.notify();
        true
    }

    /// The hint line and the documentation beside the list, if the list is open (SPEC-0072 v5
    /// behaviours 13–14).
    pub fn completion_extras(&self) -> Option<(String, Option<String>)> {
        let c = self.completion.as_ref()?;
        let doc = c
            .shown
            .get(c.selected)
            .and_then(|i| completion_model::shown_doc(i, &c.docs));
        Some((completion_model::hint(), doc))
    }

    /// How many completion requests have come back, answered or failed (for checks that wait
    /// for a language server's answer).
    pub fn completions_answered(&self) -> u64 {
        self.completions_answered
    }

    /// The completion suggestions shown, if the list is open.
    pub fn completion_items(&self) -> Option<Vec<String>> {
        self.completion
            .as_ref()
            .map(|c| c.shown.iter().map(|i| i.label.trim().to_owned()).collect())
    }

    /// The label of the selected suggestion of the open list (SPEC-0072 v20 behaviour 13).
    pub fn completion_selected_label(&self) -> Option<String> {
        let c = self.completion.as_ref()?;
        c.shown.get(c.selected).map(|i| i.label.trim().to_owned())
    }

    /// The rows of the open list as drawn: label and the grey text at the right edge (SPEC-0072
    /// v5 behaviour 10; `style.css:1` for a class name, SPEC-0042 v22 behaviour 39).
    pub fn completion_rows(&self) -> Option<Vec<(String, String)>> {
        let c = self.completion.as_ref()?;
        Some(
            c.shown
                .iter()
                .map(|i| {
                    let row = completion_model::row(i, &c.prefix);
                    (row.label, row.type_text)
                })
                .collect(),
        )
    }

    pub(super) fn completion_popup(
        &self,
        window_w: f32,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let open = self.completion.as_ref()?;
        let at = self
            .editors
            .get(&open.path)?
            .read(cx)
            .point_below(open.start)?;
        let p = Palette::current();
        let selected = open.selected;
        // Every row is one line (SPEC-0072 v4 behaviour 9): icon, label with the typed prefix
        // highlighted, signature, and the type at the right edge cut off with "…" (v5
        // behaviours 10–11).
        // The signature gives way before the type (v6 behaviour 15): the row's text room in
        // characters of the editor font.
        let text_room = ((COMPLETION_LIST_WIDTH - 60.0) / crate::fonts::editor_advance().max(1.0))
            .floor()
            .max(1.0) as usize;
        let rows = open.shown.iter().take(200).enumerate().map(|(i, item)| {
            let mut row = completion_model::row(item, &open.prefix);
            (row.signature, row.type_text) =
                completion_model::fit_row(&row.label, &row.signature, &row.type_text, text_room);
            let mut runs: Vec<(String, bool)> = Vec::new();
            for (k, ch) in row.label.chars().enumerate() {
                let hit = row.matched.contains(&k);
                match runs.last_mut() {
                    Some((text, h)) if *h == hit => text.push(ch),
                    _ => runs.push((ch.to_string(), hit)),
                }
            }
            div()
                .id(("completion-row", i))
                .relative()
                .semantics(
                    Semantics::new(Role::MenuItem)
                        .name(row.label.clone())
                        .test_id(format!("completion-row-{i}")),
                )
                // One click selects, a double click inserts (v25 behaviour 60).
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        // The editor keeps the keys.
                        window.prevent_default();
                        if let Some(c) = this.completion.as_mut() {
                            c.selected = i;
                        }
                        if e.click_count >= 2 {
                            this.accept_completion(false, cx);
                            this.auto_params(window, cx);
                        } else {
                            this.resolve_completion_doc(cx);
                        }
                        cx.notify();
                    }),
                )
                .flex()
                .items_center()
                .gap_1()
                .h(px(COMPLETION_ROW_HEIGHT))
                .px_2()
                .rounded(px(4.))
                .overflow_hidden()
                .whitespace_nowrap()
                .when(i == selected, |d| d.bg(c(p.tree_selection)))
                .children(crate::hit_targets::mark(format!("completion-row-{i}")))
                .child(
                    div()
                        .w(px(16.))
                        .h(px(16.))
                        .flex_none()
                        .children(row.icon.map(crate::icon_images::icon)),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .ml_1()
                        .font_family(crate::fonts::editor_family())
                        .children(runs.into_iter().map(|(text, hit)| {
                            div()
                                .when(hit, |d| {
                                    d.text_color(c(p.link)).font_weight(gpui::FontWeight::BOLD)
                                })
                                .child(text)
                        })),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .font_family(crate::fonts::editor_family())
                        .text_color(c(p.ui_dim))
                        .child(row.signature),
                )
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .max_w(px(COMPLETION_LIST_WIDTH - 60.))
                        .ml_2()
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_align(gpui::TextAlign::Right)
                        .text_color(c(p.ui_dim))
                        .children(crate::hit_targets::mark(format!("completion-detail-{i}")))
                        .child(row.type_text),
                )
        });
        let count = open.shown.len().min(200);
        let first = completion_model::scrolled(open.first, 0, count);
        let doc = open
            .shown
            .get(selected)
            .and_then(|i| completion_model::shown_doc(i, &open.docs));
        let list = div()
            .w(px(COMPLETION_LIST_WIDTH))
            .flex_none()
            .occlude()
            .flex()
            .flex_col()
            .py_1()
            .bg(c(p.island))
            .border_1()
            .border_color(c(p.separator))
            .rounded(px(6.))
            .shadow_lg()
            .on_scroll(cx.listener(move |this, e: &gpui::ScrollEvent, _, cx| {
                let Some(c) = this.completion.as_mut() else {
                    return;
                };
                let row = px(COMPLETION_ROW_HEIGHT);
                c.wheel -= f32::from(e.delta.pixel_delta(row).y);
                let rows = (c.wheel / COMPLETION_ROW_HEIGHT).trunc();
                c.wheel -= rows * COMPLETION_ROW_HEIGHT;
                c.first = completion_model::scrolled(first, rows as isize, count);
                cx.stop_propagation();
                cx.notify();
            }))
            .children(rows.skip(first).take(completion_model::VISIBLE_ROWS))
            // The keys that accept, at the bottom (behaviour 14).
            .child(
                div()
                    .mt_1()
                    .px_2()
                    .pt_1()
                    .border_t_1()
                    .border_color(c(p.separator))
                    .text_size(px(11.))
                    .text_color(c(p.ui_dim))
                    .whitespace_nowrap()
                    .child(match &open.expected {
                        // The type a smart list is filtered by (v8 behaviour 26, IMP-0302).
                        Some(t) => format!(
                            "{}  ·  {}",
                            completion_model::hint(),
                            t!("e3-expected", type_name = t.to_string())
                        ),
                        None => completion_model::hint(),
                    }),
            );
        // The list and the documentation of the selected suggestion beside it, both inside the
        // window (behaviours 13 and 16).
        // The editor area the list belongs to: left of the list the panel stays inside it.
        let editor_left = self
            .editors
            .get(&open.path)
            .and_then(|e| e.read(cx).caret_spot(open.start))
            .map_or(0., |(_, area)| area.left);
        let place = completion_model::doc_placement(
            window_w,
            editor_left,
            f32::from(at.x),
            COMPLETION_LIST_WIDTH,
            COMPLETION_DOC_WIDTH,
            4.0,
        );
        let panel = doc.zip(place.panel).map(|(d, (panel_x, panel_w))| {
            div()
                .id("completion-doc")
                .absolute()
                .left(px(panel_x))
                .top(at.y + px(2.))
                .w(px(panel_w))
                .max_h(px(260.))
                .flex_none()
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
                .children(crate::hit_targets::mark("completion-doc"))
                .children(doc_block_elements(&crate::doc_model::blocks(&d), p))
        });
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .child(
                    div()
                        .absolute()
                        .left(px(place.list_x))
                        .top(at.y + px(2.))
                        .children(crate::hit_targets::mark("completion-list"))
                        .child(list),
                )
                .children(panel),
        )
    }
}
