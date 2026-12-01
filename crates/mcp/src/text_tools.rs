//! The text tools of the MCP server: patches, replacements, properties files, resource bundles,
//! dictionaries and grammar. Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

#[tool_router(router = text_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Apply a unified diff to workspace text files as the window shows them, saved or not. Hunks must match exactly (offsets reported); if any fails nothing changes and the error names file, hunk and line. New files, deletions and renames are refused: use `create_file`, `delete_file`, `move_file`. Returns per file hunks, added, removed, offsets. Dry run by default; dry_run=false needs the user-granted `write` right."
    )]
    pub(crate) async fn apply_patch(
        &self,
        Parameters(args): Parameters<ApplyPatchArgs>,
    ) -> Result<CallToolResult, McpError> {
        if args.patch.len() > patch::MAX_BYTES {
            return Err(McpError::invalid_params(
                format!(
                    "the patch has {} bytes, at most {} in one call; split it",
                    args.patch.len(),
                    patch::MAX_BYTES
                ),
                None,
            ));
        }
        let files = patch::parse(&args.patch)
            .map_err(|e| McpError::invalid_params(format!("patch {e}"), None))?;
        let mut writes: Vec<(PathBuf, String, String)> = Vec::new();
        let mut answers = Vec::new();
        for f in &files {
            let (_, file) = self.source(&f.path)?;
            if writes.iter().any(|(p, ..)| *p == file) {
                return Err(McpError::invalid_params(
                    format!(
                        "{} is named twice in the patch; give each file once",
                        f.path
                    ),
                    None,
                ));
            }
            let text = self.read_document(&file)?;
            let applied = patch::apply(&text, f).map_err(|e| {
                McpError::invalid_params(format!("{}: {e}; nothing changed", f.path), None)
            })?;
            answers.push(serde_json::json!({
                "path": f.path,
                "hunks": f.hunks.len(),
                "added": applied.added,
                "removed": applied.removed,
                "offsets": applied
                    .offsets
                    .iter()
                    .map(|(hunk, offset)| serde_json::json!({"hunk": hunk, "offset": offset}))
                    .collect::<Vec<_>>(),
            }));
            writes.push((file, text, applied.text));
        }
        let applied = !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_documents(&writes, Some("Apply Patch")).await?;
        }
        json_result(serde_json::json!({ "files": answers, "applied": applied }))
    }

    #[tool(
        description = "Replace text in a workspace text file as the window shows it, saved or not. `old_text` must occur exactly once unless `replace_all` is true; none or several occurrences are an error naming the count and the 1-based lines, and nothing changes. `case_sensitive` defaults to true. Returns `replacements`, the 1-based `lines` of the replaced places and `applied`. dry_run defaults to true; dry_run=false needs the user-granted `write` right and writes through the open editor as one undo step, or to the disk when the file is not open."
    )]
    pub(crate) async fn replace_text_in_file(
        &self,
        Parameters(args): Parameters<ReplaceTextArgs>,
    ) -> Result<CallToolResult, McpError> {
        if args.old_text.is_empty() {
            return Err(McpError::invalid_params(
                "old_text is empty; name the text to replace",
                None,
            ));
        }
        let (_, file) = self.source(&args.path)?;
        let text = self.read_document(&file)?;
        let found = occurrences(&text, &args.old_text, args.case_sensitive.unwrap_or(true));
        let line_of = |byte: usize| text[..byte].matches('\n').count() + 1;
        let lines: Vec<usize> = found.iter().map(|r| line_of(r.start)).collect();
        let replace_all = args.replace_all.unwrap_or(false);
        if found.is_empty() {
            return Err(McpError::invalid_params(
                format!("{}: the text does not occur; nothing changed", args.path),
                None,
            ));
        }
        if found.len() > 1 && !replace_all {
            return Err(McpError::invalid_params(
                format!(
                    "{}: the text occurs {} times (lines {}); give more context so it occurs once, or set replace_all; nothing changed",
                    args.path,
                    found.len(),
                    lines
                        .iter()
                        .map(usize::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None,
            ));
        }
        let mut new_text = String::with_capacity(text.len());
        let mut at = 0;
        for r in &found {
            new_text.push_str(&text[at..r.start]);
            new_text.push_str(&args.new_text);
            at = r.end;
        }
        new_text.push_str(&text[at..]);
        let applied = !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, &new_text).await?;
        }
        json_result(serde_json::json!({
            "path": args.path,
            "replacements": found.len(),
            "lines": lines,
            "applied": applied,
        }))
    }

    #[tool(
        description = "Read a .properties file as java.util.Properties does: every property with its key and value (escapes resolved, continuation lines joined) and 0-based line, and the problems with the title of their fix: every place of a duplicate key (naming the other lines; fix `Remove property`, which `fix_inspection` with `properties.duplicate-key` applies to one place, SPEC-0155 v2), trailing spaces in values, and each key that other files of its resource bundle lack (`properties.missing-in-bundle`, an error naming those locales, `default` for the base file; fix `Add missing translation to <locales>`, which `fix_inspection` applies to the other files, SPEC-0163 v3)."
    )]
    pub(crate) async fn properties_file(
        &self,
        Parameters(args): Parameters<PropertiesFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (_, file) = self.source(&args.path)?;
        let text = std::fs::read_to_string(&file)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let properties: Vec<serde_json::Value> = ferris_idea_languages::properties::parse(&text)
            .into_iter()
            .map(|p| serde_json::json!({"key": p.key, "value": p.value, "line": p.line}))
            .collect();
        let line_of = |byte: usize| text[..byte].matches('\n').count();
        let problems: Vec<serde_json::Value> = ferris_idea_languages::properties::check(&text)
            .into_iter()
            .chain(ferris_idea_languages::properties::missing_in_bundle(
                &file, &text,
            ))
            .map(|i| {
                let fix = match (i.fix, &i.missing) {
                    (Some((title, _, _)), _) => Some(title.to_owned()),
                    (None, Some((key, locales))) => {
                        Some(ferris_idea_languages::inspections::bundle_fix(key, locales).title)
                    }
                    (None, None) => None,
                };
                let mut problem = serde_json::json!({
                    "id": i.id, "line": line_of(i.range.start), "message": i.message,
                    "fix": fix,
                });
                // SPEC-0163 v3 behaviour 3: the key and the locales that lack it.
                if let Some((key, locales)) = i.missing {
                    problem["key"] = key.into();
                    problem["missing"] = locales.into();
                }
                problem
            })
            .collect();
        json_result(serde_json::json!({ "properties": properties, "problems": problems }))
    }

    /// `fix_inspection` on a key missing in other files of its bundle (`SPEC-0163` v3 behaviour 3,
    /// IMP-0536): adds it with an empty value to each file that lacks it, open files in their
    /// editors, as one undo group; the dry run (default) names the files and their new texts. A
    /// fix that cannot change anything is refused with the reason.
    pub(crate) async fn add_missing_bundle_key(
        &self,
        file: &Path,
        title: &str,
        key: &str,
        dry_run: Option<bool>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.canonical_root()?;
        let changes = ferris_idea_languages::properties::add_missing_key(file, key, |p| {
            self.read_document(p).ok()
        })
        .map_err(|why| McpError::invalid_params(why, None))?;
        let applied = !dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_shown("Add Missing Key", &changes, false).await?;
        }
        let files: Vec<serde_json::Value> = changes
            .iter()
            .map(|(p, _, after)| {
                serde_json::json!({
                    "path": p.strip_prefix(&root).unwrap_or(p).display().to_string(),
                    "text": after,
                })
            })
            .collect();
        json_result(serde_json::json!({
            "applied": applied,
            "fix": title,
            "fixes": files.len(),
            "files": files,
        }))
    }

    #[tool(
        description = "The resource bundle of a .properties file: the files of the bundle in its folder with their locale (from the name, as Java reads `Messages_de_AT.properties`; empty for the base file), every key with the locales that have it, the keys missing per locale, and each key's values per locale (`default` for the base file). `set` (key, locale, value) and `remove` (key) edit the bundle as its editor does: only the property's own lines change and non-ASCII text is escaped only in ASCII files; `dry_run` defaults to true and returns the bundle as it would be and the files that would change."
    )]
    pub(crate) async fn resource_bundle(
        &self,
        Parameters(args): Parameters<ResourceBundleArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::properties::{Bundle, remove_property, set_property};
        let (root, file) = self.source(&args.path)?;
        // The bundle's files as the window shows them, saved or not (SPEC-0220 v5 behaviour 17).
        let read = |p: &Path| self.read_document(p).ok();
        let Some(bundle) = Bundle::read(&file, read) else {
            return Err(McpError::invalid_params(
                format!("{} is not a .properties file", args.path),
                None,
            ));
        };
        // Edits of the bundle editor (SPEC-0212 behaviour 6): new texts per file.
        let shown: Vec<(PathBuf, String)> = bundle
            .files
            .iter()
            .map(|p| (p.clone(), read(p).unwrap_or_default()))
            .collect();
        let mut texts = shown.clone();
        if let Some(set) = &args.set {
            let at = bundle.locale_index(&set.locale).ok_or_else(|| {
                McpError::invalid_params(format!("no locale `{}` in the bundle", set.locale), None)
            })?;
            texts[at].1 = set_property(&texts[at].1, &set.key, &set.value);
        }
        if let Some(key) = &args.remove {
            for (_, text) in &mut texts {
                *text = remove_property(text, key);
            }
        }
        let changed: Vec<String> = texts
            .iter()
            .zip(&shown)
            .filter(|((_, t), (_, before))| t != before)
            .map(|((p, _), _)| p.strip_prefix(&root).unwrap_or(p).display().to_string())
            .collect();
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run && !changed.is_empty() {
            self.require(ferris_idea_core::Grant::Write).await?;
        }
        if !dry_run {
            // Open files in their editors, all or nothing (SPEC-0220 v5 behaviour 17).
            let writes: Vec<(PathBuf, String, String)> = texts
                .iter()
                .zip(&shown)
                .map(|((p, t), (_, before))| (p.clone(), before.clone(), t.clone()))
                .collect();
            self.write_shown("Edit Resource Bundle", &writes, false)
                .await?;
        }
        let after = Bundle::read(&file, |p| {
            texts
                .iter()
                .find(|(f, _)| f == p)
                .map(|(_, t)| t.clone())
                .or_else(|| read(p))
        })
        .unwrap_or(bundle);
        let locale = |l: &str| {
            if l.is_empty() {
                "default".to_owned()
            } else {
                l.to_owned()
            }
        };
        let files_json: Vec<serde_json::Value> = after
            .files
            .iter()
            .enumerate()
            .map(|(n, p)| {
                let missing: Vec<&String> = after
                    .keys
                    .iter()
                    .filter(|k| k.values[n].is_none())
                    .map(|k| &k.key)
                    .collect();
                serde_json::json!({
                    "locale": after.locales[n],
                    "path": p.strip_prefix(&root).unwrap_or(p).display().to_string(),
                    "keys": after.keys.len() - missing.len(),
                    "missing": missing,
                })
            })
            .collect();
        let keys: std::collections::BTreeMap<&String, Vec<&String>> = after
            .keys
            .iter()
            .map(|k| {
                let locales = (0..after.locales.len())
                    .filter(|&n| k.values[n].is_some())
                    .map(|n| &after.locales[n])
                    .collect();
                (&k.key, locales)
            })
            .collect();
        let values: Vec<serde_json::Value> = after
            .keys
            .iter()
            .map(|k| {
                let by_locale: serde_json::Map<String, serde_json::Value> = after
                    .locales
                    .iter()
                    .zip(&k.values)
                    .map(|(l, v)| (locale(l), serde_json::json!(v)))
                    .collect();
                serde_json::json!({"key": k.key, "values": by_locale})
            })
            .collect();
        json_result(serde_json::json!({
            "files": files_json, "keys": keys, "values": values,
            "changed": changed, "dry_run": dry_run,
        }))
    }

    #[tool(
        description = "The project dictionary of the typo check: its words, kept in `.idea/dictionaries/project.xml` of the project as the reference keeps them; `add` saves words (dry_run defaults to true and only shows the result)."
    )]
    pub(crate) async fn project_dictionary(
        &self,
        Parameters(args): Parameters<ProjectDictionaryArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::project_dictionary as pd;
        let root = self
            .workspace
            .root()
            .canonicalize()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let file = root.join(".idea/dictionaries/project.xml");
        let mut words: std::collections::BTreeSet<String> = std::fs::read_to_string(&file)
            .map(|t| pd::parse(&t))
            .unwrap_or_default();
        let added: Vec<String> = args
            .add
            .iter()
            .map(|w| w.trim().to_lowercase())
            .filter(|w| !w.is_empty() && !words.contains(w))
            .collect();
        let applied = !args.dry_run.unwrap_or(true) && !added.is_empty();
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            for w in &added {
                pd::learn_at(&file, w).map_err(|e| McpError::internal_error(e, None))?;
            }
        }
        words.extend(added.iter().cloned());
        json_result(serde_json::json!({
            "file": ".idea/dictionaries/project.xml",
            "words": words,
            "added": added,
            "applied": applied,
        }))
    }

    #[tool(
        description = "Read-only list of the typo check's English Hunspell dictionaries: code, name, licence, size, source, SHA-256, `built_in` (US and UK), which are downloaded, the `chosen` setting and those `in_use` with their word lists. Change the choice with `set_ide_settings` `spelling_dictionary`; downloading is left to the user."
    )]
    pub(crate) async fn spelling_dictionaries(&self) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::dictionaries as d;
        let chosen = self
            .ide_settings_file
            .as_deref()
            .map(ferris_idea_core::load_ide_settings)
            .unwrap_or_default()
            .editor
            .spelling_dictionary;
        let dir = d::dictionaries_dir();
        let in_use = d::active_all(dir.as_deref(), &chosen);
        let list: Vec<serde_json::Value> = d::CATALOG
            .iter()
            .map(|e| {
                serde_json::json!({
                    "code": e.code, "name": e.name, "license": e.license,
                    "size": e.dic.0 + e.aff.0, "url": d::url(e.code, "dic"), "sha256": e.dic.1,
                    "downloaded": dir.as_deref().is_some_and(|dir| d::is_installed(dir, e.code)),
                    "built_in": d::is_built_in(e.code),
                })
            })
            .collect();
        // SPEC-0159 v4 behaviour 5: every word list in effect, built in or a downloaded file.
        let lists = d::word_lists(dir.as_deref(), &chosen);
        let word_lists: Vec<serde_json::Value> = in_use
            .iter()
            .zip(&lists)
            .map(|(code, list)| match list {
                d::WordList::File(p) => serde_json::json!({
                    "code": code, "built_in": false, "file": p.display().to_string(),
                }),
                d::WordList::BuiltIn(_) => {
                    serde_json::json!({ "code": code, "built_in": true, "file": null })
                }
            })
            .collect();
        let first_file = lists.iter().find_map(|l| match l {
            d::WordList::File(p) => Some(p.display().to_string()),
            d::WordList::BuiltIn(_) => None,
        });
        json_result(serde_json::json!({
            "dictionaries": list,
            "folder": dir.map(|p| p.display().to_string()),
            "chosen": chosen,
            "used": in_use[0],
            "in_use": in_use,
            "word_lists": word_lists,
            "word_list": first_file,
            "built_in": lists.iter().all(|l| matches!(l, d::WordList::BuiltIn(_))),
        }))
    }

    #[tool(
        description = "Check English prose such as a commit message or Markdown: repeated words, `a`/`an`, and typos with suggestions, using the dictionaries from Settings (default en_US) or `dictionary`. With one built-in dictionary, spellings of the other English variant and mixed spellings are reported too. With `context` `commit_message` it checks only while commit messages are in the grammar scope (else `checked` false). Project-ignored texts and the project dictionary are respected. Returns each problem with rule, 0-based byte start and end, text, message, replacement and, for spelling, `kind`."
    )]
    pub(crate) async fn check_grammar(
        &self,
        Parameters(args): Parameters<CheckGrammarArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::grazie;
        let text = &args.text;
        // The scope of Settings › Grammar and Style (SPEC-0155 v8 behaviour 14).
        let scope = self.load_grammar_scope();
        let commit = match args.context.as_deref() {
            None | Some("" | "text") => false,
            Some("commit_message") => true,
            Some(other) => {
                return Err(McpError::invalid_params(
                    format!("unknown context `{other}`: use `commit_message` or leave it out"),
                    None,
                ));
            }
        };
        if commit && !scope.commit_messages {
            return json_result(serde_json::json!({
                "problems": [], "typos_checked": false, "checked": false,
                "scope": scope,
                "reason": "commit messages are turned off in Settings › Editor › Natural Languages › Grammar and Style",
            }));
        }
        let prose = if args.markdown.unwrap_or(false) {
            grazie::markdown_prose(text)
        } else {
            std::iter::once(0..text.len()).collect()
        };
        let mut known = grazie::code_words(text, &prose);
        // The words of the project dictionary, in any case, as in the editor and `inspect_code`
        // (SPEC-0163 v3 behaviour 2, OBS-0117 G4).
        if let Ok(root) = self.canonical_root()
            && let Ok(xml) = std::fs::read_to_string(root.join(".idea/dictionaries/project.xml"))
        {
            known.extend(
                ferris_idea_languages::project_dictionary::parse(&xml)
                    .into_iter()
                    .map(|w| w.to_lowercase()),
            );
        }
        let (dictionary, variants) = match args.dictionary.as_deref() {
            // SPEC-0159 v4 behaviour 5: the given dictionaries instead of the chosen ones, and
            // their variant (SPEC-0155 v7 behaviour 9).
            Some(codes) if !codes.trim().is_empty() => {
                let codes = spelling_codes(codes)?;
                (
                    grazie::Dictionary::for_codes(&codes),
                    grazie::variant_mode_for(&codes),
                )
            }
            _ => (grazie::Dictionary::current(), grazie::variant_mode()),
        };
        // The workspace's ignored grammar texts (SPEC-0155 v3 behaviour 10).
        let ignored = ferris_idea_languages::grammar_ignore::file_of(self.workspace.root())
            .map(|f| ferris_idea_languages::grammar_ignore::load(&f))
            .unwrap_or_default();
        let problems: Vec<serde_json::Value> = grazie::check_with(
            text,
            &prose,
            dictionary.as_deref(),
            &known,
            variants,
        )
        .into_iter()
        .filter(|i| {
            !ferris_idea_languages::grammar_ignore::is_ignored(
                &ignored,
                text,
                i.rule,
                i.range.clone(),
            )
        })
        .map(|i| {
            let mut problem = serde_json::json!({
                "rule": i.rule, "start": i.range.start, "end": i.range.end,
                "text": &text[i.range.clone()], "message": i.message, "replacement": i.replacement,
                "suggestions": i.suggestions,
            });
            // SPEC-0155 v7 behaviour 9.
            if let Some(kind) = ferris_idea_languages::spelling_variants::kind_of(i.rule) {
                problem["kind"] = kind.into();
            }
            problem
        })
        .collect();
        json_result(serde_json::json!({
            "problems": problems, "typos_checked": dictionary.is_some(), "checked": true,
            "scope": scope,
        }))
    }
}
