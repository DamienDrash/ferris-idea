//! The code style and generation tools of the MCP server: ESLint and Prettier on a file, the run
//! markers of a file, optimizing imports and generating code (`SPEC-0122` v11). Their own tool
//! router and rows of the effects table, the open-files list, the groups and the sources of untrusted text:
//! `build.rs` finds them (ADR-0035). Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Change, Dry, Reach, TRUSTED, ToolEffect, WRITE, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;
use ferris_idea_languages::rust_generate;

/// The tools of this module split into one capability per operation (`SPEC-0361` v3.2
/// behaviours 25, 31): every kind of `generate_code` writes its file and keeps the tool's row.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{Bound, bound, split};
    const fn kind(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[Change::Files], Dry::DryRun(true), &[], &[WRITE])
    }
    &[split("generate_code", "kind", &[
        kind("constructor"),
        kind("getters"),
        kind("setters"),
        kind("getters_and_setters"),
        kind("equals_hash_code"),
        kind("to_string"),
    ])]
};

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("eslint_file", &[Change::Files], Dry::DryRun(true), &[Reach::Process], &[WRITE, TRUSTED]),
    tool("generate_choices", &[], Dry::None, &[], &[]),
    tool("generate_code", &[Change::Files], Dry::DryRun(true), &[], &[WRITE]),
    tool("optimize_imports", &[Change::Files], Dry::DryRun(true), &[Reach::Process], &[WRITE, TRUSTED]),
    tool("prettier_file", &[Change::Files], Dry::DryRun(true), &[Reach::Process], &[WRITE, TRUSTED]),
    tool("run_markers", &[], Dry::DryRun(true), &[], &[]),
];

/// These tools edit an open file through its buffer (`SPEC-0220` v4 behaviour 11).
pub(crate) const THROUGH_BUFFER_TOOLS: &[&str] = &[
    "eslint_file",
    "generate_code",
    "optimize_imports",
    "prettier_file",
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("eslint_file", Group::Editing),
    ("generate_choices", Group::Editing),
    ("generate_code", Group::Editing),
    ("optimize_imports", Group::Editing),
    ("prettier_file", Group::Editing),
    ("run_markers", Group::Run),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("eslint_file", &[S::Files, S::Process]),
    ("generate_choices", &[S::Files, S::LanguageServer]),
    ("generate_code", &[S::Files, S::LanguageServer]),
    ("optimize_imports", &[S::Files, S::LanguageServer]),
    ("prettier_file", &[S::Files, S::Process]),
    ("run_markers", &[S::Files]),
];

/// What `generate_code` makes.
#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GenerateKindArg {
    /// A constructor taking the fields.
    Constructor,
    /// Getters.
    Getters,
    /// Setters for non-final fields.
    Setters,
    /// Getters and setters.
    GettersAndSetters,
    /// `equals` and `hashCode`.
    EqualsHashCode,
    /// `toString`.
    ToString,
}

impl From<GenerateKindArg> for ferris_idea_languages::jvm::GenerateKind {
    fn from(k: GenerateKindArg) -> Self {
        match k {
            GenerateKindArg::Constructor => Self::Constructor,
            GenerateKindArg::Getters => Self::Getters,
            GenerateKindArg::Setters => Self::Setters,
            GenerateKindArg::GettersAndSetters => Self::GettersAndSetters,
            GenerateKindArg::EqualsHashCode => Self::EqualsHashCode,
            GenerateKindArg::ToString => Self::ToString,
        }
    }
}

/// Arguments of `eslint_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EslintFileArgs {
    /// Workspace-relative JavaScript or TypeScript file.
    pub path: String,
    /// Also compute what `--fix` changes (default false).
    pub fix: Option<bool>,
    /// With `fix`: dry run (default true); false writes it.
    pub dry_run: Option<bool>,
}

/// Arguments of `generate_code`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GenerateCodeArgs {
    /// Workspace-relative `.java`, `.kt` or `.rs` file.
    pub path: String,
    /// 1-based line inside the class or Rust struct.
    pub line: usize,
    /// What to generate.
    pub kind: GenerateKindArg,
    /// Java or Rust field names. Defaults to all eligible fields. A Java constructor accepts
    /// an empty list.
    pub fields: Option<Vec<String>>,
    /// Java only: a template of `generate_choices` (default `default`).
    pub template: Option<String>,
    /// Java `to_string` only: add `@Override` (default true).
    pub override_annotation: Option<bool>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `generate_choices`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GenerateChoicesArgs {
    /// Workspace-relative `.java` or `.rs` file.
    pub path: String,
    /// 1-based line inside the class or Rust struct.
    pub line: usize,
}

fn generate_offset(text: &str, line: usize, rust: bool) -> Result<usize, McpError> {
    let mut lines = text.split_inclusive('\n');
    let start = lines
        .by_ref()
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum::<usize>();
    if !rust {
        return Ok(start);
    }
    // On an indented declaration, the line starts outside the struct.
    let row = lines.next().filter(|_| line > 0).ok_or_else(|| {
        McpError::invalid_params(format!("line {line} is outside the file"), None)
    })?;
    Ok(start + row.len() - row.trim_start_matches([' ', '\t']).len())
}

#[tool_router(router = code_style_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Check a JavaScript/TypeScript file with the project's own ESLint (`node_modules/.bin/eslint` with an `eslint.config.*`/`.eslintrc*`/`eslintConfig` in or above its package, inside the workspace; nothing is downloaded). With `fix`, also the fixed text; `dry_run=false` writes it, refusing if the file changed meanwhile. Findings with 1-based line, severity, rule, message and whether `--fix` can fix them."
    )]
    async fn eslint_file(
        &self,
        Parameters(args): Parameters<EslintFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::js_tools;
        let (root, file) = self.source(&args.path)?;
        let tool = js_tools::find_eslint(&root, &file).ok_or_else(|| {
            McpError::invalid_params("no ESLint with a configuration in this project", None)
        })?;
        self.require_trusted()?;
        let text = self.read_document(&file)?;
        let fix = args.fix.unwrap_or(false);
        let (t, f, x) = (tool.clone(), file.clone(), text.clone());
        let (problems, fixed) = tokio::task::spawn_blocking(move || {
            let problems = js_tools::eslint_check(&t, &f, &x)?;
            let fixed = if fix {
                js_tools::eslint_fix(&t, &f, &x)?
            } else {
                None
            };
            Ok::<_, String>((problems, fixed))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        let applied = fix && fixed.is_some() && !args.dry_run.unwrap_or(true);
        if applied && let Some(new) = &fixed {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, new).await?;
        }
        json_result(serde_json::json!({
            "problems": problems,
            "fixed": fixed,
            "applied": applied,
        }))
    }

    #[tool(
        description = "Format a file with the project's own Prettier (`node_modules/.bin/prettier` in or above its package, inside the workspace, with the project's configuration; nothing is downloaded). Dry run by default: returns whether it changes and the formatted text; dry_run=false writes it, refusing if the file changed meanwhile."
    )]
    async fn prettier_file(
        &self,
        Parameters(args): Parameters<JvmFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::js_tools;
        let (root, file) = self.source(&args.path)?;
        let tool = js_tools::find_prettier(&root, &file)
            .ok_or_else(|| McpError::invalid_params("no Prettier in this project", None))?;
        self.require_trusted()?;
        let text = self.read_document(&file)?;
        let (t, f, x) = (tool.clone(), file.clone(), text.clone());
        let formatted = tokio::task::spawn_blocking(move || js_tools::prettier_format(&t, &f, &x))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| McpError::invalid_params(e, None))?;
        let changed = formatted != text;
        let applied = changed && !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, &formatted).await?;
        }
        json_result(serde_json::json!({
            "changed": changed,
            "applied": applied,
            "text": formatted,
        }))
    }

    #[tool(
        description = "The run markers (gutter ▶) of a file with 1-based line and the run configuration each starts. Run one with `run_command`; debug Go with `debug_start` on the file, Rust on the binary `cargo build` writes. Markers: Java/Kotlin `main` and JUnit tests (single method via Maven or Gradle), Vitest/Jest `describe`/`it`/`test`, pytest, Go and Rust tests, and the `main` of Go programs, Rust binaries and examples, and Python scripts (`kind` `main`)."
    )]
    async fn run_markers(
        &self,
        Parameters(args): Parameters<JvmFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::jvm::{Jvm, MarkerKind};
        let (root, file) = self.source(&args.path)?;
        let lang = Jvm::of(&args.path);
        // pytest, Go and Rust tests (SPEC-0045 v5 behaviour 13), the `main` of a Go program or a
        // Rust binary (SPEC-0097 v3 behaviour 8).
        let other = ferris_idea_languages::test_markers::test_file(&args.path).is_some()
            || ferris_idea_languages::main_markers::applies(&args.path);
        if lang.is_none() && !ferris_idea_core::is_js_test_file(&args.path) && !other {
            return Err(McpError::invalid_params(
                "no run markers here: run markers are in .java and .kt files, Vitest and Jest test files (*.test.*, *.spec.*), Python, Go and Rust sources; the scripts of a package.json are listed by package_scripts; run another file with run_command",
                None,
            ));
        }
        let text = std::fs::read_to_string(&file)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let rel = file
            .strip_prefix(&root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        let files = self
            .workspace
            .files()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let model = ferris_idea_core::read_project(self.workspace.root(), &files);
        let found = match lang {
            Some(lang) => ferris_idea_languages::jvm::run_markers(lang, &text),
            None if other => ferris_idea_languages::main_markers::with_tests(&rel, &text),
            None => ferris_idea_languages::js_tests::markers(&rel, &text),
        };
        let markers: Vec<serde_json::Value> = found
            .into_iter()
            .map(|m| {
                let config = match (&m.kind, &m.method) {
                    (MarkerKind::Main, _) if other => {
                        ferris_idea_core::context_config_in(&root, &model, &rel, &text)
                    }
                    _ if other => ferris_idea_core::single_test_config(
                        &model,
                        &rel,
                        &text,
                        &m.class,
                        m.method.as_deref(),
                    ),
                    (kind, None) if lang.is_none() => ferris_idea_core::js_test_config(
                        &model,
                        &rel,
                        &text,
                        &m.class,
                        *kind == MarkerKind::TestClass,
                    ),
                    (MarkerKind::TestMethod, Some(method)) => {
                        ferris_idea_core::test_method_config(&model, &rel, &text, method)
                    }
                    _ => ferris_idea_core::context_config_in(&root, &model, &rel, &text),
                };
                serde_json::json!({
                    "line": m.line + 1,
                    "kind": m.kind,
                    "class": m.class,
                    "method": m.method,
                    "run": config,
                })
            })
            .collect();
        json_result(serde_json::json!({ "path": args.path, "markers": markers }))
    }

    #[tool(
        description = "Optimize imports. Rust sorts and deduplicates `use` statements locally. Unused Rust imports are removed only from saved text in a trusted Cargo project after a fresh `cargo check` through rust-analyzer; those that tests, `cfg` code or macros may need stay in `left` with the reason. Python uses installed `ruff` (never downloaded) to remove unused imports and sort. Without it, only standalone imports the language server marks unused are removed, without sorting, and `__init__.py` is refused. JavaScript, TypeScript, Vue and Svelte need the language server's organize-imports actions. All these languages return `changed`, `removed`, `left`, `by`, `sorted`, `summary` and `text`. Java and Kotlin remove unused, duplicate, `java.lang` and same-package imports, keep wildcards, sort imports and refuse comments between imports. Dry run by default. `dry_run=false` writes only if the file has not changed meanwhile."
    )]
    pub(crate) async fn optimize_imports(
        &self,
        Parameters(args): Parameters<JvmFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        // Python: ruff, else the unused imports the language server reports (`SPEC-0329`).
        if LanguageId::detect(std::path::Path::new(&args.path)) == Some(LanguageId::Python) {
            return self
                .python_optimize_imports(&args.path, args.dry_run.unwrap_or(true))
                .await;
        }
        // Script files (`SPEC-0123` v4 behaviour 6) and Rust (`SPEC-0075` v8 behaviour 9).
        if ferris_idea_languages::format::can_organize_imports(std::path::Path::new(&args.path)) {
            return self
                .js_optimize_imports(&args.path, args.dry_run.unwrap_or(true))
                .await;
        }
        let lang = ferris_idea_languages::jvm::Jvm::of(&args.path).ok_or_else(|| {
            McpError::invalid_params(
                "not a Java, Kotlin, Rust, Python, JavaScript, TypeScript, Vue or Svelte file",
                None,
            )
        })?;
        let (_, file) = self.source(&args.path)?;
        let text = self.read_document(&file)?;
        let Some(plan) = ferris_idea_languages::jvm::optimize_imports(lang, &text)
            .map_err(|e| McpError::invalid_params(e, None))?
        else {
            return json_result(serde_json::json!({ "changed": false }));
        };
        let edit = ferris_idea_languages::jvm::TextEdit {
            range: plan.range.clone(),
            text: plan.replacement.clone(),
        };
        let applied = !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(
                &file,
                &text,
                &ferris_idea_languages::jvm::apply(&text, &[edit]),
            )
            .await?;
        }
        json_result(serde_json::json!({
            "changed": true,
            "applied": applied,
            "removed": plan.removed,
            "imports": plan.replacement,
        }))
    }

    #[tool(
        description = "List what generate_code offers at a 1-based line in a Java class or a Rust struct with named fields. Each kind lists its eligible fields with `checked` for the default selection. Only Java has templates. Reads only."
    )]
    async fn generate_choices(
        &self,
        Parameters(args): Parameters<GenerateChoicesArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::jvm::{GenerateTemplate, applicable_kinds, chooser_fields};
        let rust = args.path.ends_with(".rs");
        if !args.path.ends_with(".java") && !rust {
            return Err(McpError::invalid_params("not a .java or .rs file", None));
        }
        let (_, file) = self.source(&args.path)?;
        let text = if rust {
            self.read_document(&file)?
        } else {
            std::fs::read_to_string(&file)
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?
        };
        let offset = generate_offset(&text, args.line, rust)?;
        if rust {
            let item = rust_generate::RustStruct::at(&text, offset)
                .map_err(|e| McpError::invalid_params(e, None))?;
            let kinds: Vec<_> = item
                .kinds()
                .into_iter()
                .map(|kind| {
                    let fields: Vec<_> = item
                        .fields(kind)
                        .into_iter()
                        .map(|(name, ty)| {
                            serde_json::json!({"name": name, "type": ty, "checked": true})
                        })
                        .collect();
                    serde_json::json!({
                        "kind": kind,
                        "label": rust_generate::label(kind),
                        "fields": fields,
                        "templates": [],
                    })
                })
                .collect();
            return json_result(serde_json::json!({ "kinds": kinds }));
        }
        let kinds: Vec<_> = applicable_kinds(&text, offset)
            .into_iter()
            .map(|kind| {
                let fields: Vec<_> = chooser_fields(&text, offset, kind)
                    .into_iter()
                    .map(|(f, checked)| {
                        serde_json::json!({"name": f.name, "type": f.ty, "checked": checked})
                    })
                    .collect();
                serde_json::json!({
                    "kind": kind,
                    "label": kind.label(),
                    "fields": fields,
                    "templates": GenerateTemplate::of(kind),
                })
            })
            .collect();
        json_result(serde_json::json!({ "kinds": kinds }))
    }

    #[tool(
        description = "Generate methods at a 1-based line. In Rust structs with named fields, `constructor` makes `new` and fills omitted fields with Default::default(). Rust also supports `getters` and `setters`. Java supports all kinds on non-static fields and adds imports. See generate_choices for eligible fields and Java templates. Kotlin supports secondary `constructor`, `equals_hash_code` and `to_string` except on data classes. Dry run unless `dry_run` is false. A write refuses a file that changed meanwhile."
    )]
    async fn generate_code(
        &self,
        Parameters(args): Parameters<GenerateCodeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let kotlin = args.path.ends_with(".kt");
        let rust = args.path.ends_with(".rs");
        if !args.path.ends_with(".java") && !kotlin && !rust {
            return Err(McpError::invalid_params(
                "not a .java, .kt or .rs file",
                None,
            ));
        }
        let (_, file) = self.source(&args.path)?;
        let text = self.read_document(&file)?;
        let offset = generate_offset(&text, args.line, rust)?;
        let edits = if rust {
            if args.template.is_some() || args.override_annotation.is_some() {
                return Err(McpError::invalid_params(
                    "Rust does not support template or override_annotation",
                    None,
                ));
            }
            rust_generate::RustStruct::at(&text, offset)
                .and_then(|item| item.generate(args.kind.into(), args.fields.as_deref()))
        } else if kotlin {
            if args.fields.is_some() || args.template.is_some() {
                return Err(McpError::invalid_params(
                    "Kotlin does not support fields or template",
                    None,
                ));
            }
            ferris_idea_languages::jvm::generate_kotlin(&text, offset, args.kind.into())
        } else {
            let template = match args.template {
                Some(t) => serde_json::from_value(serde_json::json!(t)).map_err(|_| {
                    McpError::invalid_params(format!("unknown template `{t}`"), None)
                })?,
                None => ferris_idea_languages::jvm::GenerateTemplate::Default,
            };
            let options = ferris_idea_languages::jvm::GenerateOptions {
                fields: args.fields,
                template,
                override_annotation: args.override_annotation.unwrap_or(true),
            };
            ferris_idea_languages::jvm::generate_with(&text, offset, args.kind.into(), &options)
        }
        .map_err(|e| McpError::invalid_params(e, None))?;
        let new_text = ferris_idea_languages::jvm::apply(&text, &edits);
        let applied = !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, &new_text).await?;
        }
        json_result(serde_json::json!({ "applied": applied, "edits": edits, "text": new_text }))
    }
}
