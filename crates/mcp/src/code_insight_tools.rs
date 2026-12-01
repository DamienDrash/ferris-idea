//! The code insight tools of the MCP server: diagnostics, hover, hierarchies, members, extract and
//! pull-up refactorings, surround, signature help and formatting. Moved out of `lib.rs` without a
//! change (ROADMAP M8.8).

use crate::*;

#[tool_router(router = code_insight_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Errors and warnings of workspace files from their language server (clangd, rust-analyzer, pyright, typescript-language-server, gopls), followed by Ferris IDEA's own findings (`source` `Ferris IDEA`). Positions are 0-based. `min_severity` filters. A missing server is reported with its command. `paths` (at most 50) returns `files` in order, each with `diagnostics` or `error`, plus a `failed` count; one file's error never fails the others."
    )]
    pub(crate) async fn file_diagnostics(
        &self,
        Parameters(args): Parameters<DiagnosticsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let least = match args.min_severity.as_deref() {
            None => None,
            Some(s) => Some(SEVERITIES.iter().position(|x| *x == s).ok_or_else(|| {
                McpError::invalid_params(
                    format!("unknown min_severity `{s}` ({})", SEVERITIES.join(", ")),
                    None,
                )
            })?),
        };
        let wait = std::time::Duration::from_secs(args.timeout_seconds.unwrap_or(30).clamp(1, 120));
        let path = match (args.path, args.paths) {
            (Some(_), Some(_)) => {
                return Err(McpError::invalid_params(
                    "give `path` or `paths`, not both",
                    None,
                ));
            }
            (None, None) => {
                return Err(McpError::invalid_params(
                    "`path` (one file) or `paths` (several) is required",
                    None,
                ));
            }
            (None, Some(paths)) => return self.files_diagnostics(paths, wait, least).await,
            (Some(path), None) => path,
        };
        let file = self.resolve(&path)?;
        let root = self
            .workspace
            .root()
            .canonicalize()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let mut diagnostics = ferris_idea_languages::lsp::file_diagnostics(&root, &file, wait)
            .await
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        // Ferris IDEA's own findings, as the editor shows them (SPEC-0098 v5 behaviour 13).
        diagnostics.extend(ferris_idea_languages::inspections::file_findings_as_diagnostics(&file));
        if let Some(least) = least {
            keep_severity(&mut diagnostics, least);
        }
        json_result(diagnostics)
    }

    #[tool(
        description = "Hover information (type, signature, documentation) for the symbol at a position of a workspace file, from its language server. Lines and characters are 0-based; characters count Unicode scalar values."
    )]
    pub(crate) async fn hover_symbol(
        &self,
        Parameters(args): Parameters<PositionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let result = ferris_idea_languages::insight::hover(
            &root,
            &file,
            args.line,
            args.character,
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(result)
    }

    #[tool(
        description = "Call hierarchy of the function at a position of a workspace file, from its language server: direction `callers` lists who calls it, `callees` what it calls, as a tree `depth` levels deep (default 3, at most 10; at most 500 nodes). Each node has name, kind, detail, location, the call sites (in the caller's file) and whether it repeats an ancestor (recursion, not expanded). Returns null when there is no function at the position."
    )]
    pub(crate) async fn call_hierarchy(
        &self,
        Parameters(args): Parameters<CallHierarchyArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::insight::CallDirection;
        let direction = match args.direction.as_str() {
            "callers" => CallDirection::Callers,
            "callees" => CallDirection::Callees,
            other => {
                return Err(McpError::invalid_params(
                    format!("unknown direction `{other}` (callers, callees)"),
                    None,
                ));
            }
        };
        let (root, file) = self.source(&args.path)?;
        let result = ferris_idea_languages::insight::call_hierarchy_in(
            &root,
            &file,
            None,
            args.line,
            args.character,
            direction,
            args.depth.unwrap_or(3).clamp(1, 10),
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(with_relative_locations(result, &root)?)
    }

    #[tool(
        description = "Type hierarchy of the type at (or around) a position of a Java file (from jdtls, SPEC-0082 v5), a Kotlin file (from the project's syntax trees, SPEC-0082 v6: project types only, a library supertype is a leaf placed where it is named) or a JavaScript/TypeScript file (without typescript-language-server, or when it fails, from the project's syntax trees through imports and re-exports, v5): direction `class` (default) gives the superclass chain from the topmost class down to the type (marked `*`) with all its subtypes below; `supertypes` and `subtypes` start at the type. Each node has name, kind, detail (package), location and children; at most 500 nodes. Returns null when there is no type."
    )]
    pub(crate) async fn type_hierarchy(
        &self,
        Parameters(args): Parameters<TypeHierarchyArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::java_structure::TypeDirection;
        let direction = match args.direction.as_deref().unwrap_or("class") {
            "class" => TypeDirection::Class,
            "supertypes" => TypeDirection::Supertypes,
            "subtypes" => TypeDirection::Subtypes,
            other => {
                return Err(McpError::invalid_params(
                    format!("unknown direction `{other}` (class, supertypes, subtypes)"),
                    None,
                ));
            }
        };
        let (root, file) = self.source(&args.path)?;
        let result = if ferris_idea_languages::ts_structure::is_script(&file) {
            ferris_idea_languages::ts_structure::type_hierarchy_in(
                &root,
                &file,
                None,
                args.line,
                args.character,
                direction,
                INSIGHT_WAIT,
            )
            .await
        } else {
            ferris_idea_languages::java_structure::type_hierarchy_in(
                &root,
                &file,
                None,
                args.line,
                args.character,
                direction,
                INSIGHT_WAIT,
            )
            .await
        }
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(with_relative_locations(result, &root)?)
    }

    #[tool(
        description = "Gutter marks of a JavaScript, TypeScript, Java or Kotlin file: for each declaration that overrides, implements, is overridden, is implemented or is inherited from, its line, character, name, kind (overrides, implements, overridden, implemented, inherited) and targets (name, location). Script files without typescript-language-server, or when it fails, are answered from the project's syntax trees."
    )]
    pub(crate) async fn declaration_marks(
        &self,
        Parameters(args): Parameters<FileDiagnosticsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let marks = if ferris_idea_languages::java_marks::is_java(&file)
            || ferris_idea_languages::kotlin_structure::is_kotlin(&file)
        {
            ferris_idea_languages::java_marks::declaration_marks_in(
                &root,
                &file,
                None,
                INSIGHT_WAIT,
            )
            .await
        } else {
            ferris_idea_languages::ts_structure::declaration_marks_in(
                &root,
                &file,
                None,
                INSIGHT_WAIT,
            )
            .await
        }
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(marks)
    }

    #[tool(
        description = "What can be chosen for extract_interface, extract_superclass and pull_members_up at (or around) a position of a JavaScript or TypeScript file: the class's name and its members with name, kind, label, for_interface and movable."
    )]
    pub(crate) async fn class_members(
        &self,
        Parameters(args): Parameters<PositionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (_, file) = self.source(&args.path)?;
        let text = std::fs::read_to_string(&file)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let members = ferris_idea_languages::ts_refactor::class_members(
            &file,
            &text,
            args.line,
            args.character,
        )
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(members)
    }

    #[tool(
        description = "Extract Interface for the class at (or around) a position of a TypeScript file: creates the interface before the type with the signatures of `members` and adds it to `implements` (or `extends` of an interface). dry_run defaults to true and returns the edits per file; dry_run=false writes them. Refuses with the reasons when it cannot."
    )]
    pub(crate) async fn extract_interface(
        &self,
        Parameters(args): Parameters<ExtractClassArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        // Against the shown texts of the file and the other unsaved files (SPEC-0220 v4
        // behaviour 13).
        let seen = self.shown_texts(&file);
        let text = Self::text_in(&seen, &file);
        let files = Self::planned(
            &seen,
            ferris_idea_languages::ts_refactor::extract_interface_in(
                &root,
                &file,
                text.as_deref(),
                args.line,
                args.character,
                &args.name,
                &args.members,
                INSIGHT_WAIT,
            ),
        )
        .await
        .map_err(|e| McpError::invalid_params(e, None))?;
        self.finish_class_refactoring(&root, "Extract Interface", files, args.dry_run, &seen)
            .await
    }

    #[tool(
        description = "Extract Superclass for the class at (or around) a position of a JavaScript or TypeScript file: creates `class name` before it with the chosen `members`, moves them there and makes the class extend it. dry_run defaults to true and returns the edits per file; dry_run=false writes them. Refuses with the reasons when it cannot."
    )]
    pub(crate) async fn extract_superclass(
        &self,
        Parameters(args): Parameters<ExtractClassArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        // The shown text (SPEC-0220 v3 behaviour 13).
        let text = self.read_document(&file)?;
        let files = ferris_idea_languages::ts_refactor::extract_superclass(
            &file,
            &text,
            args.line,
            args.character,
            &args.name,
            &args.members,
        )
        .map_err(|e| McpError::invalid_params(e, None))?;
        let seen = [(file.clone(), text)];
        self.finish_class_refactoring(&root, "Extract Superclass", files, args.dry_run, &seen)
            .await
    }

    #[tool(
        description = "Pull Members Up for the class at (or around) a position of a JavaScript or TypeScript file: moves `members` to the end of the direct supertype named `target` (may be left out when there is only one), or adds their signature when it is an interface or `abstract` is true (an abstract class). dry_run defaults to true and returns the edits per file; dry_run=false writes them. Refuses with the reasons when it cannot."
    )]
    pub(crate) async fn pull_members_up(
        &self,
        Parameters(args): Parameters<PullMembersArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        // Against the shown texts (SPEC-0220 v4 behaviour 13).
        let seen = self.shown_texts(&file);
        let text = Self::text_in(&seen, &file);
        let files = Self::planned(
            &seen,
            ferris_idea_languages::ts_refactor::pull_members_up_in(
                &root,
                &file,
                text.as_deref(),
                args.line,
                args.character,
                args.target.as_deref(),
                &args.members,
                args.r#abstract.unwrap_or(false),
                INSIGHT_WAIT,
            ),
        )
        .await
        .map_err(|e| McpError::invalid_params(e, None))?;
        self.finish_class_refactoring(&root, "Pull Members Up", files, args.dry_run, &seen)
            .await
    }

    #[tool(
        description = "Method hierarchy of the method at a position of a workspace .java file or of the function or property at a position of a .kt file (v6, from the project's syntax trees, overloads told apart by parameter count): the types from the topmost project supertype declaring the method down through every subtype, each with `mark` `+` (defines the method), `-` (inherits it) or `!` (concrete type that must define it). Returns {method, tree} or null outside a method."
    )]
    pub(crate) async fn method_hierarchy(
        &self,
        Parameters(args): Parameters<PositionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let result = ferris_idea_languages::java_structure::method_hierarchy_in(
            &root,
            &file,
            None,
            args.line,
            args.character,
            &|_| None,
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(with_relative_locations(
            result.map(|(method, tree)| serde_json::json!({"method": method, "tree": tree})),
            &root,
        )?)
    }

    #[tool(
        description = "Go to Super Method for a position of a workspace .java or .kt file (SPEC-0082 v5, v6): the method the one at the position overrides or implements (searched through the project's supertypes), or on a type outside a method its superclass. Returns {name, location} (location null for a library type) or null."
    )]
    pub(crate) async fn super_method(
        &self,
        Parameters(args): Parameters<PositionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let result = ferris_idea_languages::java_structure::super_target_in(
            &root,
            &file,
            None,
            args.line,
            args.character,
            &|_| None,
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(with_relative_locations(result, &root)?)
    }

    #[tool(
        description = "Override/Implement Methods for the Java (via jdtls) or Kotlin class at a position. Without `add`: the overridable methods with parameters, declaring class and `unimplemented`. With `add`: inserts them with @Override/`override` and a default body. Dry run unless `dry_run` false: returns edits and new text; a real call needs the `write` right and refuses if the file changed meanwhile."
    )]
    pub(crate) async fn override_methods(
        &self,
        Parameters(args): Parameters<OverrideMethodsArgs>,
    ) -> Result<CallToolResult, McpError> {
        if !args.path.ends_with(".java") && !args.path.ends_with(".kt") {
            return Err(McpError::invalid_params("not a .java or .kt file", None));
        }
        let (root, file) = self.source(&args.path)?;
        // Against the shown text (SPEC-0220 v3 behaviour 13).
        let shown = self.editor_text(&file);
        let (ty, methods) = ferris_idea_languages::java_structure::overridable_methods_in(
            &root,
            &file,
            shown.as_deref(),
            args.line,
            args.character,
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let wanted = args.add.unwrap_or_default();
        if wanted.is_empty() {
            return json_result(serde_json::json!({ "type": ty, "methods": methods }));
        }
        let chosen: Vec<_> = methods
            .iter()
            .filter(|m| wanted.iter().any(|w| *w == m.name || *w == m.label()))
            .cloned()
            .collect();
        if chosen.is_empty() {
            return Err(McpError::invalid_params(
                format!("none of {wanted:?} can be overridden here"),
                None,
            ));
        }
        let text = self.read_document(&file)?;
        let files = ferris_idea_languages::java_structure::add_overridable_methods_in(
            &root,
            &file,
            Some(&text),
            args.line,
            args.character,
            &chosen,
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let edits: Vec<_> = files
            .iter()
            .filter(|f| f.path.canonicalize().ok() == file.canonicalize().ok())
            .flat_map(|f| f.edits.clone())
            .collect();
        let new_text = ferris_idea_languages::rename::apply_edits(&text, &edits)
            .map_err(|e| McpError::internal_error(e, None))?;
        let applied = !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, &new_text).await?;
        }
        json_result(serde_json::json!({ "applied": applied, "added": chosen, "text": new_text }))
    }

    #[tool(
        description = "Delegate Methods for the Java class at a position (SPEC-0122 v4, through jdtls): without `add` lists its fields with the methods each can forward to (those every object has left out). With `field` and `add` (names as listed) adds forwarding methods; dry_run defaults to true and returns the new text, dry_run=false writes the file (needs the write right) and refuses if it changed meanwhile."
    )]
    pub(crate) async fn delegate_methods(
        &self,
        Parameters(args): Parameters<DelegateMethodsArgs>,
    ) -> Result<CallToolResult, McpError> {
        if !args.path.ends_with(".java") {
            return Err(McpError::invalid_params("not a .java file", None));
        }
        let (root, file) = self.source(&args.path)?;
        // Against the shown text (SPEC-0220 v3 behaviour 13).
        let shown = self.editor_text(&file);
        let fields = ferris_idea_languages::java_generate::delegate_fields_in(
            &root,
            &file,
            shown.as_deref(),
            args.line,
            args.character,
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let wanted = args.add.unwrap_or_default();
        if wanted.is_empty() {
            return json_result(serde_json::json!({ "fields": fields }));
        }
        let field = args
            .field
            .as_deref()
            .and_then(|n| fields.iter().find(|f| f.name == n))
            .ok_or_else(|| McpError::invalid_params("name a listed field in `field`", None))?;
        let chosen: Vec<_> = field
            .methods
            .iter()
            .filter(|m| wanted.iter().any(|w| *w == m.name || *w == m.label()))
            .map(|m| (field.clone(), m.clone()))
            .collect();
        if chosen.is_empty() {
            return Err(McpError::invalid_params(
                format!("none of {wanted:?} can be delegated to `{}`", field.name),
                None,
            ));
        }
        let text = self.read_document(&file)?;
        let files = ferris_idea_languages::java_generate::add_delegate_methods_in(
            &root,
            &file,
            Some(&text),
            args.line,
            args.character,
            &chosen,
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let edits: Vec<_> = files
            .iter()
            .filter(|f| f.path.canonicalize().ok() == file.canonicalize().ok())
            .flat_map(|f| f.edits.clone())
            .collect();
        let new_text = ferris_idea_languages::rename::apply_edits(&text, &edits)
            .map_err(|e| McpError::internal_error(e, None))?;
        let applied = !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, &new_text).await?;
        }
        json_result(serde_json::json!({ "applied": applied, "text": new_text }))
    }

    #[tool(
        description = "The import hint for a Java file (SPEC-0122 v4, through jdtls): the unresolved class names the server reports, each with its 0-based position and the fully qualified classes that would import it. Apply one with apply_code_action and the title `Import 'Name' (package)`. Reads only."
    )]
    pub(crate) async fn import_hint(
        &self,
        Parameters(args): Parameters<ImportHintArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::java_generate::{import_candidates_at, unresolved_name};
        if !args.path.ends_with(".java") {
            return Err(McpError::invalid_params("not a .java file", None));
        }
        let (root, file) = self.source(&args.path)?;
        let diagnostics = ferris_idea_languages::lsp::file_diagnostics(&root, &file, INSIGHT_WAIT)
            .await
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let mut hints = Vec::new();
        for d in &diagnostics {
            let Some(name) = unresolved_name(&d.message) else {
                continue;
            };
            let candidates = import_candidates_at(
                &root,
                &file,
                None,
                d.start_line,
                d.start_character,
                name,
                INSIGHT_WAIT,
            )
            .await
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            hints.push(serde_json::json!({
                "name": name,
                "line": d.start_line,
                "character": d.start_character,
                "candidates": candidates,
            }));
        }
        json_result(serde_json::json!({ "hints": hints }))
    }

    #[tool(
        description = "Surround With for Java: wraps whole statement lines start_line..end_line (1-based, inclusive) of a workspace .java file in `kind` (if, if_else, while, do_while, for, try_catch, try_finally, try_catch_finally, synchronized, runnable, braces), indenting them one step. A local variable declared in the lines and used after them is declared before the construct and assigned inside. dry_run defaults to true and returns the new text; dry_run=false writes the file (needs the write right) and refuses if it changed meanwhile."
    )]
    pub(crate) async fn surround_with(
        &self,
        Parameters(args): Parameters<SurroundWithArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::java_structure::{SurroundKind, offset_of, surround};
        if !args.path.ends_with(".java") {
            return Err(McpError::invalid_params("not a .java file", None));
        }
        let kind = SurroundKind::parse(&args.kind).ok_or_else(|| {
            McpError::invalid_params(format!("unknown kind `{}`", args.kind), None)
        })?;
        let (_, file) = self.source(&args.path)?;
        let text = self.read_document(&file)?;
        let start = offset_of(&text, args.start_line.saturating_sub(1), 0);
        let end = offset_of(
            &text,
            args.end_line.max(args.start_line).saturating_sub(1),
            usize::MAX,
        );
        let s = surround(&text, start..end, kind).map_err(|e| McpError::invalid_params(e, None))?;
        let mut new_text = text.clone();
        new_text.replace_range(s.range.clone(), &s.text);
        let applied = !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, &new_text).await?;
        }
        json_result(serde_json::json!({ "applied": applied, "text": new_text }))
    }

    #[tool(
        description = "Signatures of the call around a position of a workspace file (parameter info), from its language server: each overload's label, documentation and parameter ranges (chars of the label), the active overload and the parameter the position is in. Lines and characters are 0-based; characters count Unicode scalar values. Returns null outside a call."
    )]
    pub(crate) async fn signature_help(
        &self,
        Parameters(args): Parameters<PositionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let result = ferris_idea_languages::insight::signature_help_in(
            &root,
            &file,
            None,
            args.line,
            args.character,
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(result)
    }

    #[tool(
        description = "Format a workspace file (or a `range`) as Reformat Code does. A whole file of a trusted project with `node_modules/.bin/prettier` uses Prettier and its config; Python uses an installed `ruff` or `black` (nothing is installed; else it names what to install); SQL and Markdown without Prettier are formatted by Ferris IDEA (whitespace only, whole files); otherwise the language server formats. `formatter` and `code_style` say what applied; indentation follows `.editorconfig`, the project code style or Code Style. Unformattable files give an error saying why. Dry run unless `dry_run` false, which refuses if the file changed since."
    )]
    pub(crate) async fn format_file(
        &self,
        Parameters(args): Parameters<FormatFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::format::{
            FormatOptions, OWN_FORMATTER, OwnFormatter, plan_format_in,
        };
        let (root, file) = self.source(&args.path)?;
        let range = args
            .range
            .map(|[sl, sc, el, ec]| ferris_idea_languages::insight::Range {
                start_line: sl,
                start_character: sc,
                end_line: el,
                end_character: ec,
            });
        // Python: the project's ruff or black; pyright has no formatter (`SPEC-0329`).
        if LanguageId::detect(&file) == Some(LanguageId::Python) {
            return self
                .python_format_file(&root, &file, range, args.dry_run.unwrap_or(true))
                .await;
        }
        // The project's Prettier where Reformat Code uses it: a whole file of a trusted project
        // (`SPEC-0123` v4 behaviour 5a).
        if range.is_none()
            && self.require_trusted().is_ok()
            && let Some(tool) = ferris_idea_languages::js_tools::find_prettier(&root, &file)
        {
            return self
                .prettier_format_file(&root, &file, tool, args.dry_run.unwrap_or(true))
                .await;
        }
        // The indentation nobody chose: `.editorconfig`, else the project's own scheme, else
        // Code Style for the language (`SPEC-0043` v5 behaviour 1, `SPEC-0150` v6 behaviour 8).
        let style = self
            .ide_settings_file
            .as_deref()
            .map(ferris_idea_core::load_ide_settings)
            .unwrap_or_default()
            .code_style;
        let (defaults, mut resolved) = FormatOptions::resolved(&file, Some(&root), &style);
        let options = FormatOptions {
            tab_size: args.tab_size.unwrap_or(defaults.tab_size),
            insert_spaces: args.insert_spaces.unwrap_or(defaults.insert_spaces),
            ..defaults
        };
        if args.tab_size.is_some() || args.insert_spaces.is_some() {
            resolved.indent_source = ferris_idea_core::project_code_style::StyleSource::Argument;
        }
        resolved.tab_size = options.tab_size;
        resolved.insert_spaces = options.insert_spaces;
        let own = OwnFormatter::of(&file);
        // The server formats the shown text (SPEC-0220 v3 behaviour 13).
        let shown = self.editor_text(&file);
        let planned = match (own, &range) {
            // Ferris IDEA's own SQL formatter, which lives with the SQL lexer (behaviour 11).
            (Some(OwnFormatter::Sql), None) => shown
                .clone()
                .map(Ok)
                .unwrap_or_else(|| std::fs::read_to_string(&file))
                .map_err(|e| ferris_idea_languages::lsp::LspError::Io(e.to_string()))
                .and_then(|old| {
                    let new = ferris_idea_database::sql_format::format_sql(
                        &old,
                        options.tab_size as usize,
                    );
                    OwnFormatter::Sql.plan(&file, &old, new)
                }),
            _ => {
                plan_format_in(
                    &root,
                    &file,
                    shown.as_deref(),
                    range.as_ref(),
                    options,
                    INSIGHT_WAIT,
                )
                .await
            }
        };
        let mut plan = planned.map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let applied = !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            // Through the buffer when the file is open (SPEC-0220 v3 behaviours 13 and 14).
            let seen = Self::seen_text(&file, &shown);
            self.write_file_edits(std::slice::from_ref(&plan.edits), &seen, None)
                .await?;
        }
        if let Ok(rel) = plan.edits.path.strip_prefix(&root) {
            plan.edits.path = rel.to_path_buf();
        }
        // The server that formatted (`SPEC-0043` v3 behaviour 7), or Ferris IDEA itself (v5).
        let server = LanguageId::detect(&file)
            .filter(|_| own.is_none())
            .and_then(|l| ferris_idea_languages::servers::resolve_for(l, &root).ok());
        json_result(serde_json::json!({
            "applied": applied,
            "plan": plan,
            "formatter": match own {
                Some(_) => Some(OWN_FORMATTER),
                None => server.as_ref().map(|s| s.candidate.program),
            },
            "formatter_path": server.as_ref().map(|s| &s.command),
            "code_style": resolved,
        }))
    }
}
