//! The symbol tools of the MCP server: change signature, locations, usages, completion and name
//! suggestions. Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

#[tool_router(router = symbol_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Change Signature of the function at a position of a workspace file: reorder, rename, remove or add parameters, and rewrite its declarations and every call to match. The language server only finds the declaration and the references; Ferris IDEA rewrites the lists. Without parameters it returns the current list. Dry run by default: returns the edits per file and the calls left unchanged (skipped, with the reason); dry_run=false writes the files, refusing if any changed since."
    )]
    pub(crate) async fn change_signature(
        &self,
        Parameters(args): Parameters<ChangeSignatureArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::signature;
        let (root, file) = self.source(&args.path)?;
        // Against the shown texts of the file and the other unsaved files (SPEC-0220 v4
        // behaviour 13).
        let seen = self.shown_texts(&file);
        let shown = Self::text_in(&seen, &file);
        let mut plan = Self::planned(
            &seen,
            signature::plan_change_signature_in(
                &root,
                &file,
                shown.as_deref(),
                args.line,
                args.character,
                args.parameters.as_deref(),
                INSIGHT_WAIT,
            ),
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let applied = if args.dry_run.unwrap_or(true) || args.parameters.is_none() {
            false
        } else {
            self.require(ferris_idea_core::Grant::Write).await?;
            // The window keeps it as its undo group (SPEC-0193 v5 behaviour 10).
            let name = format!("Change Signature of {}", plan.function);
            self.write_file_edits(&plan.files, &seen, Some(&name))
                .await?;
            true
        };
        for f in &mut plan.files {
            if let Ok(rel) = f.path.strip_prefix(&root) {
                f.path = rel.to_path_buf();
            }
        }
        json_result(serde_json::json!({"applied": applied, "plan": plan}))
    }

    #[tool(
        description = "Definition, all references, the declaration of its type (type_definition) or its implementations and overrides (implementation) for the symbol at a position of a workspace file, from its language server. In an HTML file the definition of a class or id is every rule for it in the linked stylesheets, the `<style>` blocks and the project's other CSS, SCSS and Less files, and the definition of a jump link's fragment is the element with that id, from Ferris IDEA's own syntax trees without a server. Paths in the result are workspace-relative when inside the workspace. References: including the declaration."
    )]
    pub(crate) async fn find_symbol_locations(
        &self,
        Parameters(args): Parameters<SymbolLocationsArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::insight::LocationKind;
        let kind = match args.kind.as_str() {
            "definition" => LocationKind::Definition,
            "references" => LocationKind::References,
            "type_definition" => LocationKind::TypeDefinition,
            "implementation" => LocationKind::Implementation,
            other => {
                return Err(McpError::invalid_params(
                    format!(
                        "unknown kind `{other}` (definition, references, type_definition, implementation)"
                    ),
                    None,
                ));
            }
        };
        let (root, file) = self.source(&args.path)?;
        let found = ferris_idea_languages::insight::locations(
            &root,
            &file,
            args.line,
            args.character,
            kind,
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        // Class, package, module and the server's name of each place (SPEC-0081 v2 behaviour 5);
        // without them the places are still given.
        let contexts = ferris_idea_languages::context::contexts_in(
            &root,
            &file,
            None,
            &found,
            std::time::Duration::from_secs(5),
        )
        .await
        .unwrap_or_default();
        let out: Vec<serde_json::Value> = found
            .into_iter()
            .enumerate()
            .map(|(i, l)| {
                let path = l
                    .path
                    .strip_prefix(&root)
                    .unwrap_or(&l.path)
                    .to_string_lossy()
                    .into_owned();
                let mut v = serde_json::json!({"path": path, "range": l.range});
                if let Some(c) = contexts.get(i) {
                    for (key, value) in [
                        ("container", &c.container),
                        ("package", &c.package),
                        ("symbol", &c.symbol),
                    ] {
                        if let Some(value) = value {
                            v[key] = serde_json::json!(value);
                        }
                    }
                    v["module"] = serde_json::json!(c.module);
                }
                v
            })
            .collect();
        json_result(out)
    }

    #[tool(
        description = "Find Usages for the symbol at a position of a workspace file (saved content): declaration and usages grouped by file (`in_file` true: only this file) from the language server within `timeout_s`; when slower or no server is installed, whole-word text occurrences in files of the same extension. CSS class and id selectors add HTML uses from Ferris IDEA's own index (`source: own_index`). Each usage has a `kind` (import, call, write, read, type, declaration, other, Go extras, `comment`); `count` counts code usages, `comment_count` comment mentions. The symbol's own declaration is never listed. Usages: path, line, character, line text. Fallback: marked `source: text` with a note why."
    )]
    pub(crate) async fn find_usages(
        &self,
        Parameters(args): Parameters<FindUsagesArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::find_usages::{DEADLINE, find_usages_in};
        let timeout = match args.timeout_s {
            None => DEADLINE,
            Some(s @ 1..=60) => std::time::Duration::from_secs(s),
            Some(other) => {
                return Err(McpError::invalid_params(
                    format!("timeout_s must be 1–60, not {other}"),
                    None,
                ));
            }
        };
        let (root, file) = self.source(&args.path)?;
        let text = std::fs::read_to_string(&file)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let lines: Vec<&str> = text.lines().collect();
        let symbol = lines
            .get(args.line as usize)
            .map(|l| word_at(l, args.character as usize))
            .unwrap_or_default();
        if symbol.is_empty() {
            return Err(McpError::invalid_params("no symbol at that position", None));
        }
        let found = find_usages_in(
            &root,
            &file,
            None,
            args.line,
            args.character,
            &symbol,
            timeout,
            None,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        // Find Usages in File (SPEC-0293 v7 behaviour 19).
        let found = match args.in_file {
            Some(true) => found.only_in(&file),
            _ => found,
        };
        let relative = |p: &std::path::Path| {
            p.strip_prefix(root.canonicalize().unwrap_or(root.clone()))
                .or_else(|_| p.strip_prefix(&root))
                .unwrap_or(p)
                .to_string_lossy()
                .into_owned()
        };
        let mut files: Vec<serde_json::Value> = Vec::new();
        let mut current: Option<(String, Vec<serde_json::Value>, Vec<String>)> = None;
        for (k, u) in found.usages.iter().enumerate() {
            let path = relative(&u.path);
            if current.as_ref().is_none_or(|(p, _, _)| *p != path) {
                if let Some((p, list, _)) = current.take() {
                    files.push(serde_json::json!({"path": p, "usages": list}));
                }
                let content = std::fs::read_to_string(&u.path).unwrap_or_default();
                current = Some((
                    path.clone(),
                    Vec::new(),
                    content.lines().map(str::to_owned).collect(),
                ));
            }
            if let Some((_, list, lines)) = current.as_mut() {
                let line_text = lines
                    .get(u.range.start_line as usize)
                    .map(|l| l.trim().to_owned())
                    .unwrap_or_default();
                let mut usage = serde_json::json!({
                    "line": u.range.start_line,
                    "character": u.range.start_character,
                    "text": line_text,
                });
                // Kind, module, package, class and method (SPEC-0293 v3 behaviour 15).
                if let Some(d) = found.details.get(k) {
                    // A use in an HTML file from Ferris IDEA's own index (SPEC-0293 v5 behaviour 17).
                    if d.own_index {
                        usage["source"] = serde_json::json!("own_index");
                    }
                    usage["kind"] = serde_json::json!(d.kind);
                    usage["module"] = serde_json::json!(d.context.module);
                    for (key, value) in [
                        ("package", &d.context.package),
                        ("class", &d.context.container),
                        ("method", &d.context.method),
                    ] {
                        if let Some(value) = value {
                            usage[key] = serde_json::json!(value);
                        }
                    }
                }
                list.push(usage);
            }
        }
        if let Some((p, list, _)) = current.take() {
            files.push(serde_json::json!({"path": p, "usages": list}));
        }
        let declaration = found.target.declaration.as_ref().map(|d| {
            serde_json::json!({"path": relative(&d.path), "line": d.range.start_line, "character": d.range.start_character})
        });
        json_result(serde_json::json!({
            "target": {"name": found.target.name, "declaration": declaration, "outside": found.target.outside, "kind": found.target.kind},
            // Code usages; mentions in comments are counted apart (SPEC-0293 v12 behaviour 30).
            "count": ferris_idea_languages::find_usages::code_usages(&found.details),
            "comment_count": found.usages.len() - ferris_idea_languages::find_usages::code_usages(&found.details),
            "files": files,
            "source": found.source,
            "note": found.note,
        }))
    }

    #[tool(
        description = "Completion proposals at a position of a workspace file from its language server: label, kind, detail and insert text. Narrowed by the identifier left of the position as the editor's list is, and paged (`total`, `items`, `next_offset`); file and project declarations rank first, marked with `declared_in`. `details` resolves declaration, parameters and type. Also without a language server: HTML `class`/`id` values propose stylesheet classes and ids; Java `${…}` placeholders and `@ConfigProperty` names propose configuration keys with their values (secrets masked); application properties/YAML files propose keys the code reads but the file lacks."
    )]
    pub(crate) async fn complete_code(
        &self,
        Parameters(args): Parameters<CompleteCodeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let all = ferris_idea_languages::insight::complete(
            &root,
            &file,
            args.line,
            args.character,
            COMPLETE_CODE_ASKED,
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        // Narrowed by the typed prefix with the editor list's matcher, then one page of it
        // (SPEC-0072 v18 behaviour 55).
        // In an HTML `class` or `id` value the typed name includes `-` (SPEC-0072 v15 behaviour 52).
        let prefix = std::fs::read_to_string(&file)
            .map(|t| {
                ferris_idea_languages::completion_filter::typed_prefix_in(
                    &file,
                    &t,
                    args.line as usize,
                    args.character as usize,
                )
            })
            .unwrap_or_default();
        let matched = ferris_idea_languages::completion_filter::filter(&all, &prefix);
        let total = matched.len();
        let offset = args.offset.unwrap_or(0);
        let mut items: Vec<_> = matched
            .into_iter()
            .skip(offset)
            .take(args.limit.unwrap_or(50).clamp(1, 500))
            .collect();
        // Python is resolved without being asked, within a budget (SPEC-0072 v10 behaviour 46).
        let python = ferris_idea_languages::LanguageId::detect(&file)
            == Some(ferris_idea_languages::LanguageId::Python);
        let budget = match args.details {
            Some(true) => Some(None),
            Some(false) => None,
            None => python.then_some(Some(COMPLETE_CODE_RESOLVE_BUDGET)),
        };
        if let Some(budget) = budget {
            let resolved = ferris_idea_languages::insight::resolve_details_within(
                &root,
                &file,
                None,
                &items,
                INSIGHT_WAIT,
                budget,
            )
            .await
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            for (item, r) in items.iter_mut().zip(resolved) {
                let Some(r) = r else { continue };
                if item.label_detail.is_none()
                    && item.description.is_none()
                    && let Some(d) = &r.detail
                {
                    let (signature, ty) =
                        ferris_idea_languages::script_completion::detail_parts(&item.label, d);
                    item.label_detail = signature;
                    item.description = ty;
                }
                item.detail = item.detail.take().or(r.detail);
                item.documentation = item.documentation.take().or(r.documentation);
            }
            if python {
                // The origin is an extra: a list without one is still the answer.
                let _ = ferris_idea_languages::python_origin::add_origins_in(
                    &root,
                    &file,
                    None,
                    args.line,
                    args.character,
                    &mut items,
                    COMPLETE_CODE_ORIGIN_WAIT,
                )
                .await;
            }
        }
        let next = offset + items.len();
        let mut page = serde_json::json!({
            "prefix": prefix,
            "total": total,
            "offset": offset,
            "items": items,
        });
        if next < total {
            page["next_offset"] = next.into();
        }
        json_result(page)
    }

    #[tool(
        description = "Smart type completion at a position of a workspace file: the type expected there and the completion items of a fitting type, best first. Expected type: from a declaration, assignment, argument or return."
    )]
    pub(crate) async fn smart_complete_code(
        &self,
        Parameters(args): Parameters<SmartCompleteCodeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let text = std::fs::read_to_string(&file)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let found = ferris_idea_languages::smart::smart_complete_in(
            &root,
            &file,
            &text,
            args.line,
            args.character,
            args.limit.unwrap_or(50),
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(found)
    }

    #[tool(
        description = "Suggested variable names for a value or for one element of a collection, from its expression and type, best first."
    )]
    pub(crate) async fn suggest_names(
        &self,
        Parameters(args): Parameters<SuggestNamesArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::names::{NameKind, suggest};
        let kind = if args.element.unwrap_or(false) {
            NameKind::Element
        } else {
            NameKind::Value
        };
        json_result(suggest(
            kind,
            args.expression.as_deref(),
            args.type_name.as_deref(),
        ))
    }
}
