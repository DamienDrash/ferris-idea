//! The editor tools of the MCP server: symbols, editor actions and keystrokes, multi-caret previews,
//! inlay hints, highlights, semantic tokens and the keymap. Moved out of `lib.rs` without a change
//! (ROADMAP M8.8).

use crate::*;

/// The tools of this module split into one capability per operation (`SPEC-0361` v4 behaviours
/// 25, 33): every action of `editor_action` previews and writes nothing.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{Bound, bound, split};
    use crate::effects::{Dry, Reach};
    const fn preview(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[], Dry::None, &[Reach::Process], &[])
    }
    &[split("editor_action", "action", &[
        preview("duplicate"),
        preview("delete_lines"),
        preview("move_lines_up"),
        preview("move_lines_down"),
        preview("join_lines"),
        preview("toggle_comment"),
        preview("indent"),
        preview("outdent"),
        preview("newline"),
        preview("type"),
        preview("backspace"),
        preview("matching_bracket"),
        preview("move_element_left"),
        preview("move_element_right"),
        preview("expand_word"),
        preview("expand_word_backward"),
        preview("sort_lines"),
        preview("reverse_lines"),
        preview("transpose"),
        preview("add_carets_to_line_ends"),
        preview("indents_to_spaces"),
        preview("indents_to_tabs"),
        preview("copy_absolute_path"),
        preview("copy_file_name"),
        preview("copy_content_root_path"),
        preview("copy_source_root_path"),
        preview("copy_path_with_line"),
        preview("copy_reference"),
        preview("cut_to_line_end"),
        preview("auto_indent_lines"),
        preview("context_info"),
        preview("fold_block"),
        preview("fold_selection"),
        preview("collapse_all"),
        preview("expand_all"),
        preview("collapse_recursively"),
        preview("expand_recursively"),
        preview("expand_all_to_level"),
        preview("expand_to_level"),
        preview("collapse_doc_comments"),
        preview("expand_doc_comments"),
        preview("increase_font_size"),
        preview("decrease_font_size"),
        preview("complete_statement"),
        preview("unwrap"),
    ])]
};

#[tool_router(router = editor_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Symbols of a workspace file (functions, types, fields, …) in document order with kind, line and nesting depth, from its language server. For a Python file each function and method carries its parameter list in `detail`, such as `(a, b=2, *args, **kw)`, and parameters and local variables of functions are left out. An HTML file lists its elements nested as in the document, kind `element`, each named with its id and classes (`main#prices.card`) and with the `href` of a `link` or `a` and the `src` of an `img` or `script` as detail, from Ferris IDEA's own syntax tree without a server."
    )]
    pub(crate) async fn document_symbols(
        &self,
        Parameters(args): Parameters<DocumentSymbolsArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::structure;
        let (root, file) = self.source(&args.path)?;
        let mut symbols = ferris_idea_languages::insight::symbols(&root, &file, INSIGHT_WAIT)
            .await
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        if args.inherited.unwrap_or(false) {
            symbols = structure::with_inherited_in(&root, &file, None, symbols, INSIGHT_WAIT)
                .await
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            for s in &mut symbols {
                if let Some(p) = s.path.take() {
                    s.path = Some(p.strip_prefix(&root).map(|r| r.to_path_buf()).unwrap_or(p));
                }
            }
        }
        if args.structure.unwrap_or(false) {
            symbols = structure::ordered(structure::filtered(
                structure::without_packages(symbols),
                args.anonymous.unwrap_or(false),
                args.lambdas.unwrap_or(false),
            ));
        }
        json_result(symbols)
    }

    #[tool(
        description = "Preview an editor action (see `action`) on a workspace file at the given carets, as the editor does it. Returns the resulting text and 1-based carets; the file is not written and the clipboard is not touched (copy actions return `copied`). Some actions add fields: `changed_lines`, `folds`, `context`, `choices`, `font_size`. copy_reference gives the qualified symbol name from the language server, else path and line. unwrap where nothing can be unwrapped and auto_indent_lines in a language without braces are errors."
    )]
    pub(crate) async fn editor_action(
        &self,
        Parameters(args): Parameters<EditorActionArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_editor::{Caret, Carets, Position, TextBuffer};
        let path = self.resolve(&args.path)?;
        let text = std::fs::read_to_string(&path)
            .map_err(|e| McpError::invalid_params(format!("{}: {e}", args.path), None))?;
        let mut buf = TextBuffer::from_text(&text);
        let offset = |buf: &TextBuffer, line: usize, column: usize| {
            buf.position_to_offset(Position::new(
                line.saturating_sub(1),
                column.saturating_sub(1),
            ))
            .map_err(|e| McpError::invalid_params(format!("{line}:{column}: {e}"), None))
        };
        let mut list = Vec::new();
        for c in &args.carets {
            let head = offset(&buf, c.line, c.column)?;
            let anchor = match (c.anchor_line, c.anchor_column) {
                (Some(l), Some(col)) => offset(&buf, l, col)?,
                _ => head,
            };
            list.push(Caret::select(anchor, head));
        }
        if list.is_empty() {
            return Err(McpError::invalid_params("no carets given", None));
        }
        let mut carets = Carets::from_carets(list);
        let unit = args.indent.clone().unwrap_or_else(|| "    ".into());
        let mut matching = None;
        let mut changed_lines = None;
        let mut copied = None;
        let mut reference = None;
        let mut symbols_unavailable = None;
        let mut context = None;
        let mut fold = None;
        let mut folds = None;
        let mut font_size = None;
        let mut at_limit = None;
        let mut choices: Option<Vec<String>> = None;
        // The syntax tree of the file, for the actions that need one.
        let syntax = || {
            let tsx = path.extension().is_some_and(|e| e == "tsx");
            LanguageId::detect(&path)
                .and_then(|l| {
                    ferris_idea_languages::syntax::SyntaxDocument::new(l, tsx, &text).ok()
                })
                .ok_or_else(|| McpError::invalid_params("this file has no syntax tree", None))
        };
        let lines_json = |first: usize, last: usize| serde_json::json!({"first_line": first + 1, "last_line": last + 1});
        // The first caret, 0-based, for the actions that copy a line or a symbol.
        let (caret_line, caret_column) = (
            args.carets[0].line.saturating_sub(1),
            args.carets[0].column.saturating_sub(1),
        );
        match args.action.as_str() {
            // SPEC-0057 v6 behaviour 28: what the clipboard would get is `copied`.
            "cut_to_line_end" => {
                let mut state = ferris_idea_editor::EditorState::new(&text);
                state.carets = carets.clone();
                ferris_idea_editor::perform(&mut state, "EditorCutLineEnd");
                copied = state.clipboard.take().map(|c| c.text);
                buf = state.buffer;
                carets = state.carets;
            }
            "auto_indent_lines" => {
                let mut state = ferris_idea_editor::EditorState::new(&text);
                state.carets = carets.clone();
                state.indent = unit.clone();
                state.language = LanguageId::detect(&path).map(|l| l.lsp_id().to_owned());
                ferris_idea_editor::perform(&mut state, "AutoIndentLines");
                if let Some(message) = state.message.take() {
                    return Err(McpError::invalid_params(message, None));
                }
                changed_lines = Some(
                    (0..buf.len_lines())
                        .filter(|l| buf.line(*l) != state.buffer.line(*l))
                        .count(),
                );
                buf = state.buffer;
                carets = state.carets;
            }
            "context_info" => {
                let doc = syntax()?;
                let byte = text
                    .char_indices()
                    .nth(carets.primary().head)
                    .map_or(text.len(), |(b, _)| b);
                let around = doc.definitions_around(byte);
                let first_visible = args.first_visible_line.unwrap_or(1).saturating_sub(1);
                let shown = args.shown_line.map(|l| l.saturating_sub(1));
                context = ferris_idea_languages::syntax::context_declaration(
                    &around,
                    first_visible,
                    shown,
                )
                .map(|d| {
                    serde_json::json!({
                        "line": d.line + 1,
                        "name": d.name,
                        "kind": d.kind,
                        "text": buf.line(d.line).unwrap_or_default(),
                    })
                });
            }
            // SPEC-0083 v7 behaviour 17: what the action would fold with nothing folded.
            "fold_block" => {
                if LanguageId::detect(&path) != Some(LanguageId::Java) {
                    return Err(McpError::invalid_params(
                        "fold_block knows the code blocks of Java files only",
                        None,
                    ));
                }
                fold = syntax()?
                    .code_blocks_around(carets.primary().head)
                    .into_iter()
                    .find(|(first, last)| last > first)
                    .map(|(first, last)| lines_json(first, last));
            }
            "fold_selection" => {
                let line = |o: usize| buf.offset_to_position(o).map_or(0, |p| p.line);
                let primary = carets.primary();
                if primary.is_empty() {
                    // The innermost foldable region around the caret.
                    let at = line(primary.head);
                    fold = syntax().ok().and_then(|doc| {
                        doc.folding()
                            .into_iter()
                            .filter(|f| f.start_line <= at && at <= f.end_line)
                            .min_by_key(|f| f.end_line - f.start_line)
                            .map(|f| lines_json(f.start_line, f.end_line))
                    });
                } else {
                    let range = primary.range();
                    // A line break at the selection's end is not counted.
                    let mut end = range.end;
                    if buf.char_at(end - 1) == Some('\n') {
                        end -= 1;
                    }
                    if end > range.start && buf.char_at(end - 1) == Some('\r') {
                        end -= 1;
                    }
                    let (first, last) = (line(range.start), line(end));
                    fold = (last > first).then(|| lines_json(first, last));
                }
            }
            // SPEC-0083 v8 behaviour 23: the regions the action leaves folded in the saved file
            // when nothing was folded before, each with the text shown in its place.
            "collapse_all"
            | "expand_all"
            | "collapse_recursively"
            | "expand_recursively"
            | "expand_all_to_level"
            | "expand_to_level"
            | "collapse_doc_comments"
            | "expand_doc_comments" => {
                use ferris_idea_languages::folding::{Outline, innermost_around, outermost_of};
                let outline = Outline::of(&syntax()?);
                let at = buf
                    .offset_to_position(carets.primary().head)
                    .map_or(0, |p| p.line);
                let level = || match args.level {
                    Some(level @ 1..=5) => Ok(level),
                    _ => Err(McpError::invalid_params(
                        format!("{} needs `level`, 1 to 5", args.action),
                        None,
                    )),
                };
                let folded = match args.action.as_str() {
                    "collapse_all" => outermost_of(&outline.collapse_all()),
                    "collapse_recursively" => {
                        innermost_around(&outline.lines, at).into_iter().collect()
                    }
                    "expand_all_to_level" => outline.all_to_level(level()?),
                    "expand_to_level" => outline
                        .to_level(level()?, at)
                        .map_or_else(Vec::new, |(_, folds)| folds),
                    "collapse_doc_comments" => outline.docs.clone(),
                    // Expanding leaves nothing folded where nothing was folded.
                    _ => Vec::new(),
                };
                folds = Some(
                    folded
                        .into_iter()
                        .map(|(first, last)| {
                            let mut v = lines_json(first, last);
                            v["collapsed_text"] = serde_json::json!(
                                outline.look(first, last).map_or("...", |l| l.text.as_str())
                            );
                            v
                        })
                        .collect::<Vec<_>>(),
                );
            }
            // SPEC-0129 v4 behaviour 8: the size the action would set; nothing is written.
            "increase_font_size" | "decrease_font_size" => {
                let size = self
                    .ide_settings_file
                    .as_deref()
                    .map(ferris_idea_core::load_ide_settings)
                    .unwrap_or_default()
                    .clamped()
                    .editor
                    .font_size;
                let delta = if args.action == "increase_font_size" {
                    1.0
                } else {
                    -1.0
                };
                let next = ferris_idea_core::font_size_step(size, delta);
                font_size = Some(next.unwrap_or(size));
                at_limit = Some(next.is_none());
            }
            // SPEC-0332 behaviour 17.
            "sort_lines" | "reverse_lines" => {
                let order = if args.action == "sort_lines" {
                    ferris_idea_editor::small::LineOrder::Sorted
                } else {
                    ferris_idea_editor::small::LineOrder::Reversed
                };
                ferris_idea_editor::small::permute_lines(&mut buf, &mut carets, order);
            }
            "transpose" => ferris_idea_editor::small::transpose(&mut buf, &mut carets),
            "add_carets_to_line_ends" => {
                ferris_idea_editor::small::carets_at_line_ends(&buf, &mut carets);
            }
            "indents_to_spaces" | "indents_to_tabs" => {
                let tab = args.tab_size.unwrap_or(4);
                if !(1..=32).contains(&tab) {
                    return Err(McpError::invalid_params(
                        format!("tab_size must be 1–32, not {tab}"),
                        None,
                    ));
                }
                changed_lines = Some(ferris_idea_editor::small::convert_indents(
                    &mut buf,
                    &mut carets,
                    tab,
                    args.action == "indents_to_tabs",
                ));
            }
            "copy_absolute_path" => copied = Some(path.display().to_string()),
            "copy_file_name" => {
                copied = path.file_name().map(|n| n.to_string_lossy().into_owned());
            }
            "copy_content_root_path" => {
                copied = path
                    .strip_prefix(self.workspace.root())
                    .ok()
                    .map(|rel| rel.to_string_lossy().replace('\\', "/"));
            }
            // SPEC-0332 v2 behaviour 17: the path below the source folder, the reference name
            // with the line, the symbol around the first caret.
            "copy_source_root_path" => {
                let roots = ferris_idea_core::source_roots::folders(self.workspace.root());
                let below = ferris_idea_core::source_roots::containing(&roots, &path)
                    .and_then(|source| ferris_idea_languages::reference_name::below(&path, source));
                copied = Some(below.ok_or_else(|| {
                    McpError::invalid_params(format!("{} is in no source folder", args.path), None)
                })?);
            }
            "copy_path_with_line" | "copy_reference" => {
                use ferris_idea_languages::reference_name;
                let root = self.workspace.root();
                let roots = ferris_idea_core::source_roots::folders(root);
                let fallback = reference_name::with_line(
                    &reference_name::file_name(&path, root, &roots),
                    caret_line,
                );
                let language = LanguageId::detect(&path);
                let mut name = None;
                if args.action == "copy_reference" && reference_name::has_rules(language) {
                    match ferris_idea_languages::insight::symbols(root, &path, INSIGHT_WAIT).await {
                        Ok(symbols) => {
                            name = reference_name::qualified_name(
                                language,
                                reference_name::module_of(language, root, &path, &roots).as_deref(),
                                &text,
                                &symbols,
                                caret_line as u64,
                                caret_column as u64,
                            );
                        }
                        Err(e) => symbols_unavailable = Some(e.to_string()),
                    }
                }
                if args.action == "copy_reference" {
                    reference = Some(if name.is_some() { "symbol" } else { "line" });
                }
                copied = Some(name.unwrap_or(fallback));
            }
            "duplicate" => ferris_idea_editor::duplicate(&mut buf, &mut carets),
            "delete_lines" => ferris_idea_editor::delete_lines(&mut buf, &mut carets),
            "move_lines_up" => ferris_idea_editor::move_lines(&mut buf, &mut carets, true),
            "move_lines_down" => ferris_idea_editor::move_lines(&mut buf, &mut carets, false),
            "join_lines" => ferris_idea_editor::join_lines(&mut buf, &mut carets),
            "toggle_comment" => {
                let token = args
                    .comment_token
                    .clone()
                    .or_else(|| {
                        ferris_idea_languages::line_comment_of(LanguageId::detect(&path), &path)
                            .map(str::to_owned)
                    })
                    .ok_or_else(|| {
                        McpError::invalid_params(
                            "this language has no line comment; pass comment_token",
                            None,
                        )
                    })?;
                ferris_idea_editor::toggle_line_comment(
                    &mut buf,
                    &mut carets,
                    &ferris_idea_editor::CommentStyle::new(&token),
                );
            }
            "indent" => ferris_idea_editor::indent_lines(&mut buf, &mut carets, &unit, false),
            "outdent" => ferris_idea_editor::indent_lines(&mut buf, &mut carets, &unit, true),
            "newline" => ferris_idea_editor::smart_newline(
                &mut buf,
                &mut carets,
                &ferris_idea_editor::NewlineOptions {
                    unit: unit.clone(),
                    indent_after: vec!['{', '(', '[', ':'],
                },
            ),
            // In overwrite mode the text takes the place of what stands after the carets
            // (SPEC-0057 v6 behaviour 28).
            "type" if args.overwrite.unwrap_or(false) => {
                let typed = args.text.clone().unwrap_or_default();
                if typed.is_empty() {
                    return Err(McpError::invalid_params("type needs a text", None));
                }
                let mut state = ferris_idea_editor::EditorState::new(&text);
                state.carets = carets.clone();
                state.overwrite = true;
                ferris_idea_editor::type_text(&mut state, &typed);
                buf = state.buffer;
                carets = state.carets;
            }
            "type" => {
                let text = args.text.clone().unwrap_or_default();
                let mut chars = text.chars();
                let (Some(ch), None) = (chars.next(), chars.next()) else {
                    return Err(McpError::invalid_params(
                        "type needs exactly one character in text",
                        None,
                    ));
                };
                ferris_idea_editor::type_char(&mut buf, &mut carets, ch);
            }
            "backspace" => ferris_idea_editor::backspace_pair(&mut buf, &mut carets),
            // SPEC-0056 v4 behaviour 19.
            "move_element_left" | "move_element_right" => {
                let tsx = path.extension().is_some_and(|e| e == "tsx");
                let doc = LanguageId::detect(&path)
                    .and_then(|l| {
                        ferris_idea_languages::syntax::SyntaxDocument::new(l, tsx, &text).ok()
                    })
                    .ok_or_else(|| {
                        McpError::invalid_params(
                            "this file has no syntax tree to take a list from",
                            None,
                        )
                    })?;
                let lists: Vec<_> = carets
                    .carets()
                    .iter()
                    .map(|c| doc.list_elements(c.head))
                    .collect();
                ferris_idea_editor::move_element(
                    &mut buf,
                    &mut carets,
                    &lists,
                    args.action == "move_element_left",
                );
            }
            // SPEC-0057 v5 behaviour 23.
            "expand_word" | "expand_word_backward" => {
                let count = args.count.unwrap_or(1);
                if !(1..=100).contains(&count) {
                    return Err(McpError::invalid_params(
                        format!("count must be 1–100, not {count}"),
                        None,
                    ));
                }
                let id = if args.action == "expand_word" {
                    "HippieCompletion"
                } else {
                    "HippieBackwardCompletion"
                };
                let mut state = ferris_idea_editor::EditorState::new(&text);
                state.carets = carets.clone();
                for _ in 0..count {
                    ferris_idea_editor::perform(&mut state, id);
                }
                buf = state.buffer;
                carets = state.carets;
            }
            // SPEC-0056 v5 behaviour 20.
            "complete_statement" => {
                let mut state = ferris_idea_editor::EditorState::new(&text);
                state.carets = carets.clone();
                state.indent = unit.clone();
                state.language = LanguageId::detect(&path).map(|l| l.lsp_id().to_owned());
                ferris_idea_editor::perform(&mut state, "EditorCompleteStatement");
                buf = state.buffer;
                carets = state.carets;
            }
            // SPEC-0056 v5 behaviour 21: `level` 1 is the innermost block.
            "unwrap" => {
                let language = LanguageId::detect(&path).map(|l| l.lsp_id());
                let lines: Vec<String> = text
                    .split('\n')
                    .map(|l| l.trim_end_matches('\r').to_owned())
                    .collect();
                let found = ferris_idea_editor::statement::unwrap_choices(
                    &lines,
                    caret_line,
                    caret_column,
                    language,
                );
                if found.is_empty() {
                    return Err(McpError::invalid_params("Nothing to unwrap here", None));
                }
                let level = args.level.unwrap_or(1);
                let chosen = found.get(level.wrapping_sub(1)).ok_or_else(|| {
                    McpError::invalid_params(
                        format!("level must be 1–{}, not {level}", found.len()),
                        None,
                    )
                })?;
                let (range, body) = ferris_idea_editor::statement::unwrapped(&lines, chosen);
                let nl = buf.line_ending().as_str();
                let start = buf
                    .position_to_offset(Position::new(range.start, 0))
                    .unwrap_or(0);
                let end = if range.end >= buf.len_lines() {
                    buf.len_chars()
                } else {
                    buf.position_to_offset(Position::new(range.end, 0))
                        .unwrap_or(buf.len_chars())
                };
                let mut replacement = body.join(nl);
                if range.end < buf.len_lines() && !body.is_empty() {
                    replacement.push_str(nl);
                }
                let _ = buf.replace(start..end, &replacement);
                carets = Carets::new(start);
                choices = Some(found.iter().map(|u| u.label.clone()).collect::<Vec<_>>());
            }
            "matching_bracket" => {
                let at = carets.primary().head;
                matching = ferris_idea_editor::matching_bracket(&buf, at).map(|o| {
                    let p = buf.offset_to_position(o).unwrap_or_default();
                    serde_json::json!({"line": p.line + 1, "column": p.column + 1})
                });
            }
            other => {
                return Err(McpError::invalid_params(
                    format!("unknown action {other}"),
                    None,
                ));
            }
        }
        let pos = |o: usize| {
            let p = buf.offset_to_position(o).unwrap_or_default();
            serde_json::json!({"line": p.line + 1, "column": p.column + 1})
        };
        let carets_out: Vec<serde_json::Value> = carets
            .carets()
            .iter()
            .map(|c| serde_json::json!({"head": pos(c.head), "anchor": pos(c.anchor)}))
            .collect();
        json_result(serde_json::json!({
            "text": buf.text(),
            "carets": carets_out,
            "matching": matching,
            "changed_lines": changed_lines,
            "copied": copied,
            "reference": reference,
            "symbols_unavailable": symbols_unavailable,
            "context": context,
            "fold": fold,
            "folds": folds,
            "font_size": font_size,
            "at_limit": at_limit,
            "choices": choices,
        }))
    }

    #[tool(
        description = "Press keystrokes in an editor on a workspace file, as the editor view does: each keystroke (keymap notation such as `meta shift UP`, `alt UP`, `BACK_SPACE`) is looked up in the bundled default or macOS keymap and the first editor command bound to it is carried out (`Editor…` actions first, as in a focused editor) (caret motion, smart Home, page moves, selection stages, copy/cut/paste with whole lines, indentation, line commands, undo/redo); a step with `text` types it. Returns per step the bound actions and the one carried out, and the final text and carets (1-based); the file is not written."
    )]
    pub(crate) async fn editor_keystrokes(
        &self,
        Parameters(args): Parameters<EditorKeystrokesArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_editor::{Caret, Carets, EditorState, Position, Viewport};
        use ferris_idea_ui::keymap::{Keymap, Keystroke};
        let path = self.resolve(&args.path)?;
        let text = std::fs::read_to_string(&path)
            .map_err(|e| McpError::invalid_params(format!("{}: {e}", args.path), None))?;
        let keymap = match args.keymap.as_deref() {
            None | Some("default") => Keymap::bundled_default(),
            Some("macos") => Keymap::bundled_macos(),
            Some(other) => {
                return Err(McpError::invalid_params(
                    format!("unknown keymap {other}; use default or macos"),
                    None,
                ));
            }
        };
        let mut state = EditorState::new(&text);
        if let Some(indent) = args.indent {
            state.indent = indent;
        }
        state.viewport = Viewport {
            first_line: 0,
            lines: args.viewport_lines.unwrap_or(40).max(1),
        };
        let language = LanguageId::detect(&path);
        // A Makefile or an ignore file comments lines without a language (SPEC-0004 v12
        // behaviour 23).
        state.comment = ferris_idea_languages::line_comment_of(language, &path).map(str::to_owned);
        // Block comments, statements and paste indentation know the language (SPEC-0056 v3,
        // SPEC-0057 v3).
        state.block_comment = language
            .and_then(LanguageId::block_comment)
            .map(|(o, c)| (o.to_owned(), c.to_owned()));
        state.language = language.map(|l| l.lsp_id().to_owned());
        let tsx = path.extension().is_some_and(|e| e == "tsx");
        let offset = |buf: &ferris_idea_editor::TextBuffer, line: usize, column: usize| {
            buf.position_to_offset(Position::new(
                line.saturating_sub(1),
                column.saturating_sub(1),
            ))
            .map_err(|e| McpError::invalid_params(format!("{line}:{column}: {e}"), None))
        };
        let mut list = Vec::new();
        for c in &args.carets {
            let head = offset(&state.buffer, c.line, c.column)?;
            let anchor = match (c.anchor_line, c.anchor_column) {
                (Some(l), Some(col)) => offset(&state.buffer, l, col)?,
                _ => head,
            };
            list.push(Caret::select(anchor, head));
        }
        state.carets = Carets::from_carets(list);
        let mut steps = Vec::new();
        for step in &args.steps {
            match (&step.keys, &step.text) {
                (Some(keys), None) => {
                    let stroke = Keystroke::parse(keys)
                        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
                    let bound = keymap.actions_for(&stroke, None);
                    // Extend Selection grows along the syntax tree (SPEC-0057 v3 behaviour 13).
                    if let Some(l) = language
                        && bound.contains(&"EditorSelectWord")
                    {
                        let at = state.carets.primary().range();
                        state.structure = ferris_idea_languages::syntax::SyntaxDocument::new(
                            l,
                            tsx,
                            &state.buffer.text(),
                        )
                        .map(|d| d.selection_ranges(at))
                        .unwrap_or_default();
                    }
                    // Previous/next method and Move Element take the declarations and the lists
                    // from the syntax tree (SPEC-0071 v9 behaviour 12, SPEC-0056 v4 behaviour 19).
                    if let Some(l) = language
                        && bound.iter().any(|id| {
                            matches!(
                                *id,
                                "MethodUp" | "MethodDown" | "MoveElementLeft" | "MoveElementRight"
                            )
                        })
                        && let Ok(doc) = ferris_idea_languages::syntax::SyntaxDocument::new(
                            l,
                            tsx,
                            &state.buffer.text(),
                        )
                    {
                        state.methods = doc.method_offsets();
                        state.lists = state
                            .carets
                            .carets()
                            .iter()
                            .map(|c| doc.list_elements(c.head))
                            .collect();
                    }
                    let done = ferris_idea_editor::editor_first(&bound)
                        .into_iter()
                        .find(|id| ferris_idea_editor::perform(&mut state, id));
                    state.structure.clear();
                    state.methods.clear();
                    state.lists.clear();
                    steps.push(serde_json::json!({
                        "keys": keys,
                        "bound": bound,
                        "performed": done,
                    }));
                }
                (None, Some(text)) => {
                    ferris_idea_editor::type_text(&mut state, text);
                    steps.push(serde_json::json!({"text": text}));
                }
                _ => {
                    return Err(McpError::invalid_params(
                        "each step needs exactly one of keys or text",
                        None,
                    ));
                }
            }
        }
        let buf = &state.buffer;
        let pos = |o: usize| {
            let p = buf.offset_to_position(o).unwrap_or_default();
            serde_json::json!({"line": p.line + 1, "column": p.column + 1})
        };
        let carets_out: Vec<serde_json::Value> = state
            .carets
            .carets()
            .iter()
            .map(|c| serde_json::json!({"head": pos(c.head), "anchor": pos(c.anchor)}))
            .collect();
        json_result(serde_json::json!({
            "steps": steps,
            "text": buf.text(),
            "carets": carets_out,
            "clipboard": state.clipboard.as_ref().map(|c| &c.text),
        }))
    }

    #[tool(
        description = "Preview a multi-caret edit: put a caret on every occurrence of a text in a workspace file (as 'select all occurrences' does) and type the replacement at all of them. Returns the number of carets, their character offsets before the edit and the resulting text; the file is not written."
    )]
    pub(crate) async fn preview_multi_caret_edit(
        &self,
        Parameters(args): Parameters<MultiCaretEditArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_editor::{Carets, TextBuffer};
        if args.occurrence.is_empty() {
            return Err(McpError::invalid_params(
                "the occurrence text is empty",
                None,
            ));
        }
        let path = self.resolve(&args.path)?;
        let text = std::fs::read_to_string(&path)
            .map_err(|e| McpError::invalid_params(format!("{}: {e}", args.path), None))?;
        let mut buffer = TextBuffer::from_text(&text);
        let Some(byte) = text.find(&args.occurrence) else {
            return json_result(serde_json::json!({"carets": 0, "offsets": [], "text": text}));
        };
        let start = text[..byte].chars().count();
        let mut carets = Carets::new(start);
        carets.add_selection(start, start + args.occurrence.chars().count());
        carets.select_all_occurrences(&buffer);
        let offsets: Vec<usize> = carets.carets().iter().map(|c| c.range().start).collect();
        carets.type_text(&mut buffer, &args.replacement);
        json_result(serde_json::json!({
            "carets": offsets.len(), "offsets": offsets, "text": buffer.text(),
        }))
    }

    #[tool(
        description = "Preview a column (block) edit as an ⌥-drag selection does it: the rectangle between two corners (0-based line and column) selects the same columns on every line, lines shorter than that get a caret at their end, and the replacement is typed into each. Returns the parts selected as character ranges and the resulting text; the file is not written."
    )]
    pub(crate) async fn preview_column_edit(
        &self,
        Parameters(args): Parameters<ColumnEditArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_editor::{Carets, Position, TextBuffer};
        let path = self.resolve(&args.path)?;
        let text = std::fs::read_to_string(&path)
            .map_err(|e| McpError::invalid_params(format!("{}: {e}", args.path), None))?;
        let mut buffer = TextBuffer::from_text(&text);
        let mut carets = Carets::new(0);
        carets.block(
            &buffer,
            Position::new(args.from_line, args.from_column),
            Position::new(args.to_line, args.to_column),
        );
        let parts: Vec<[usize; 2]> = carets
            .carets()
            .iter()
            .map(|c| [c.range().start, c.range().end])
            .collect();
        carets.type_text(&mut buffer, &args.replacement);
        json_result(serde_json::json!({ "parts": parts, "text": buffer.text() }))
    }

    #[tool(
        description = "Files created, modified, deleted or renamed in the workspace since the previous call of this tool (excluded directories such as .git and target are ignored). The first call records the baseline and reports nothing."
    )]
    pub(crate) async fn file_changes(&self) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::FileChange;
        let now = self
            .workspace
            .snapshot()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let previous = self
            .last_snapshot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(now.clone());
        let Some(previous) = previous else {
            return json_result(serde_json::json!({"baseline": true, "changes": []}));
        };
        let path = |p: &Path| p.to_string_lossy().into_owned();
        let changes: Vec<serde_json::Value> = ferris_idea_core::diff(&previous, &now)
            .iter()
            .map(|c| match c {
                FileChange::Created(p) => serde_json::json!({"kind": "created", "path": path(p)}),
                FileChange::Modified(p) => serde_json::json!({"kind": "modified", "path": path(p)}),
                FileChange::Deleted(p) => serde_json::json!({"kind": "deleted", "path": path(p)}),
                FileChange::Renamed { from, to } => {
                    serde_json::json!({"kind": "renamed", "from": path(from), "path": path(to)})
                }
            })
            .collect();
        json_result(serde_json::json!({"baseline": false, "changes": changes}))
    }

    #[tool(
        description = "Inlay hints of a workspace file from its language server, as the editor shows them: parameter name hints (0-based line and character, label), omitting already-named and single arguments (Kotlin: literal arguments only). JavaScript/TypeScript also get inferred type hints (`is_type`) and enum values (`is_value`). Optional line range; empty when the server offers none."
    )]
    pub(crate) async fn inlay_hints(
        &self,
        Parameters(args): Parameters<HighlightFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let hints =
            ferris_idea_languages::inlay::parameter_hints_in(&root, &file, None, INSIGHT_WAIT)
                .await
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let first = args.start_line.unwrap_or(0) as u64;
        let last = args.end_line.map_or(u64::MAX, |l| l as u64);
        let hints: Vec<_> = hints
            .into_iter()
            .filter(|h| h.line >= first && h.line <= last)
            .collect();
        json_result(serde_json::json!({ "hints": hints }))
    }

    #[tool(
        description = "Usage counts of a workspace file's declarations from its language server, as the editor shows them inline: name, kind, 0-based line, count of distinct using places and `source`. Counts types, methods, functions, constructors, fields, properties and enum members, not locals. Java, JavaScript, TypeScript and Kotlin also give `inheritors` (subtypes, overriding members) and list unused declarations with count 0; elsewhere unused ones are left out. At most 200 declarations per call; `from_line`/`to_line` limit the range. `complete` is false when the timeout ended first."
    )]
    pub(crate) async fn usage_counts(
        &self,
        Parameters(args): Parameters<UsageCountsArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::usages::{Plan, usage_counts_planned};
        let (root, file) = self.source(&args.path)?;
        let wait = std::time::Duration::from_secs(args.timeout_seconds.unwrap_or(60).clamp(1, 120));
        let plan = match (args.from_line, args.to_line) {
            (None, None) => Plan::default(),
            (from, to) => Plan::lines(from.unwrap_or(0), to.unwrap_or(u64::MAX)),
        };
        let counted = usage_counts_planned(&root, &file, None, wait, &plan)
            .await
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(serde_json::json!({ "types": counted.counts, "complete": counted.complete }))
    }

    #[tool(
        description = "Occurrences of the symbol at a position within its file, from the language server's document highlights: `occurrences` in text order with 0-based ranges and `kind` (`write`, `read`, `text`). Empty off a symbol. `offered` false when the server lacks the feature; nothing is guessed. `next` and `previous` are the indexes the editor's next/previous-usage actions go to. For other files use `find_usages`."
    )]
    pub(crate) async fn document_highlights(
        &self,
        Parameters(args): Parameters<PositionArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::occurrences::{Highlights, document_highlights_in};
        let (root, file) = self.source(&args.path)?;
        let found = document_highlights_in(
            &root,
            &file,
            None,
            args.line,
            args.character,
            INSIGHT_WAIT,
            None,
            false,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        match found {
            Highlights::Found(occurrences) => {
                // Where the step actions lead from here (SPEC-0295 v2 behaviour 15).
                let spans: Vec<((u64, u64), (u64, u64))> = occurrences
                    .iter()
                    .map(|o| {
                        (
                            (o.range.start_line, o.range.start_character),
                            (o.range.end_line, o.range.end_character),
                        )
                    })
                    .collect();
                let at = (args.line, args.character);
                json_result(serde_json::json!({
                    "offered": true,
                    "occurrences": occurrences,
                    "next": ferris_idea_languages::occurrences::neighbour(&spans, at, true),
                    "previous": ferris_idea_languages::occurrences::neighbour(&spans, at, false),
                }))
            }
            Highlights::NotOffered(server) | Highlights::NotReady(server) => json_result(
                serde_json::json!({ "offered": false, "server": server, "occurrences": [], "next": null, "previous": null }),
            ),
            Highlights::TooLarge => Err(McpError::invalid_params(
                "the file is larger than 8 MiB; usages are not highlighted in it",
                None,
            )),
        }
    }

    #[tool(
        description = "Semantic tokens of a workspace file from its language server: 0-based line, start and end character (Unicode scalar values), type (method, property, parameter, …), modifiers (declaration, static, readonly, …) and the colour-scheme key the editor paints it with (null keeps the syntax colour). Optionally limited to a line range; empty when the server offers no semantic tokens."
    )]
    pub(crate) async fn semantic_tokens(
        &self,
        Parameters(args): Parameters<HighlightFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let tokens =
            ferris_idea_languages::semantic::semantic_tokens_in(&root, &file, None, INSIGHT_WAIT)
                .await
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let first = args.start_line.unwrap_or(0) as u64;
        let last = args.end_line.map_or(u64::MAX, |l| l as u64);
        let tokens: Vec<_> = tokens
            .into_iter()
            .filter(|t| t.line >= first && t.line <= last)
            .collect();
        json_result(serde_json::json!({ "tokens": tokens }))
    }

    #[tool(
        description = "Syntax highlighting tokens of a workspace file (Tree-sitter): 0-based line, start and end character (Unicode scalar values) and kind such as keyword, string, comment, function, type. A .sql file is read in its dialect (its data source's, else the one its path names, else PostgreSQL): comments, strings, quoted names, variables, separators such as GO and the dialect's keywords. Optionally limited to a line range."
    )]
    pub(crate) async fn highlight_file(
        &self,
        Parameters(args): Parameters<HighlightFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        let doc = self.syntax_document(&args.path)?;
        let text = doc.text().to_owned();
        // Char offset of each line start.
        let mut starts = vec![0usize];
        for (i, c) in text.chars().enumerate() {
            if c == '\n' {
                starts.push(i + 1);
            }
        }
        let first = args.start_line.unwrap_or(0).min(starts.len() - 1);
        let last = args.end_line.unwrap_or(usize::MAX).min(starts.len() - 1);
        let total = text.chars().count();
        let from = starts[first];
        let to = starts.get(last + 1).copied().unwrap_or(total);
        let mut spans = doc.highlight_range(from..to);
        // A SQL file is coloured by its dialect's lexis over the grammar, as in the editor
        // (SPEC-0005 v7 behaviour 20).
        if doc.language() == LanguageId::Sql {
            let dialect = self.sql_file_dialect(&args.path);
            let layer: Vec<_> = ferris_idea_database::dialect_colours(&text, dialect)
                .into_iter()
                .map(|c| (c.range, c.kind))
                .collect();
            spans = ferris_idea_languages::syntax::with_layer(spans, &layer, from..to);
        }
        let mut tokens = Vec::new();
        for span in spans {
            // Split spans that cross line breaks into one token per line.
            let mut line = starts.partition_point(|&s| s <= span.start) - 1;
            let mut start = span.start;
            while start < span.end && line <= last {
                let line_end = starts.get(line + 1).map_or(total, |s| s - 1);
                let end = span.end.min(line_end);
                if line >= first && end > start {
                    tokens.push(serde_json::json!({
                        "line": line, "start_character": start - starts[line],
                        "end_character": end - starts[line], "kind": span.kind,
                    }));
                }
                line += 1;
                start = starts.get(line).copied().unwrap_or(span.end);
            }
        }
        json_result(tokens)
    }

    #[tool(
        description = "Look up the bundled keymaps (the reference IDE's default keymap for Windows/Linux, or macOS) or the user's keymap (`user`): shortcuts of an action, or actions bound to a keystroke such as `alt J` or `control MULTIPLY, 1`. Results include display text."
    )]
    pub(crate) async fn keymap_lookup(
        &self,
        Parameters(args): Parameters<KeymapLookupArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_ui::keymap::{Keymap, Keystroke};
        let invalid = |m: String| McpError::invalid_params(m, None);
        let map = match args.keymap.as_str() {
            "default" => Keymap::bundled_default(),
            "macos" => Keymap::bundled_macos(),
            "user" => self.user_keymap(),
            other => {
                return Err(invalid(format!(
                    "unknown keymap `{other}` (default, macos, user)"
                )));
            }
        };
        let mut out = serde_json::Map::new();
        if let Some(action) = &args.action {
            let shortcuts: Vec<serde_json::Value> = map
                .shortcuts(action)
                .iter()
                .map(|s| serde_json::json!({"shortcut": s, "display": s.display(map.macos)}))
                .collect();
            out.insert("shortcuts".into(), shortcuts.into());
        }
        if let Some(keys) = &args.keystroke {
            let mut parts = keys.splitn(2, ',');
            let first = Keystroke::parse(parts.next().unwrap_or_default())
                .map_err(|e| invalid(e.to_string()))?;
            let second = parts
                .next()
                .map(|s| Keystroke::parse(s.trim()))
                .transpose()
                .map_err(|e| invalid(e.to_string()))?;
            out.insert(
                "actions".into(),
                map.actions_for(&first, second.as_ref()).into(),
            );
        }
        if out.is_empty() {
            return Err(invalid("give an action or a keystroke".into()));
        }
        out.insert("keymap".into(), map.name.clone().into());
        json_result(out)
    }
}
