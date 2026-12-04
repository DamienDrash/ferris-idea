//! The IDE settings tools of the MCP server: `ide_settings` reads and `set_ide_settings` changes
//! the user's settings as the Settings dialog shows them. Their own tool router and their own rows
//! of the effects table, the groups and the sources of untrusted text: `build.rs` finds them
//! (ADR-0035). Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Change, Dry, RUN, SETTINGS, ToolEffect, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("ide_settings", &[], Dry::None, &[], &[]),
    tool("set_ide_settings", &[Change::Settings], Dry::DryRun(true), &[], &[RUN, SETTINGS]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("ide_settings", Group::Ide),
    ("set_ide_settings", Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] =
    &[("ide_settings", &[]), ("set_ide_settings", &[])];

/// A change of the grammar scope through `set_ide_settings` (`SPEC-0155` v8 behaviour 14).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GrammarPatch {
    /// Check commit messages (`check_grammar` with `context` `commit_message`).
    pub commit_messages: Option<bool>,
    /// The file type the switches below change, e.g. `Java`, `Markdown`, `Plain text`.
    pub file_type: Option<String>,
    /// Check files of the type at all.
    pub enabled: Option<bool>,
    /// Ordinary comments.
    pub comments: Option<bool>,
    /// Documentation comments and Python docstrings.
    pub documentation: Option<bool>,
    /// String literals (off by default).
    pub string_literals: Option<bool>,
}

/// Arguments of `set_ide_settings`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SetIdeSettingsArgs {
    /// Editor font size in pixels (8–40).
    pub font_size: Option<f32>,
    /// Line spacing (1.0–2.0).
    pub line_spacing: Option<f32>,
    /// Font ligatures in the editor, e.g. `->` drawn as one arrow (SPEC-0150 v2; off by default).
    pub ligatures: Option<bool>,
    /// Remove trailing spaces on save, except on the caret line.
    pub strip_trailing_spaces: Option<bool>,
    /// Add a final line break on save.
    pub ensure_line_break_at_end: Option<bool>,
    /// Colour code from the language server's semantic tokens (SPEC-0290).
    pub semantic_highlighting: Option<bool>,
    /// Parameter name hints before call arguments (SPEC-0291).
    pub parameter_hints: Option<bool>,
    /// Fold one-line Java methods when a file opens (SPEC-0083 v2).
    pub fold_one_line_methods: Option<bool>,
    /// Fold the import block of a Java or Kotlin file when it opens (SPEC-0083 v4).
    pub fold_imports: Option<bool>,
    /// Resolved configuration values in place of `${…}` placeholders (SPEC-0115 v5).
    pub config_values: Option<bool>,
    /// When the folding arrows in the gutter are shown: `always` or `hover` (only at folded
    /// regions and while the pointer is over the editor; the default) (SPEC-0083 v8).
    pub folding_arrows: Option<String>,
    /// Dictionaries of the typo check (SPEC-0159 v4): one code or several separated by commas,
    /// e.g. `en_GB` or `en_GB,en_US`, each built in or downloaded; empty for the default.
    pub spelling_dictionary: Option<String>,
    /// Scope of the grammar and spelling checks (SPEC-0155 v8 behaviour 14): `commit_messages`
    /// (bool), and for one `file_type` (as the status bar names it, e.g. `Java`, `Markdown`,
    /// `Plain text`) the switches `enabled`, `comments`, `documentation`, `string_literals`.
    pub grammar: Option<GrammarPatch>,
    /// Usage counts of type declarations (SPEC-0292).
    pub usage_counts: Option<bool>,
    /// The usage counts on rows above the declarations instead of at the line end (SPEC-0292 v2).
    pub usage_counts_above: Option<bool>,
    /// The main author of each declaration at the end of its line (SPEC-0292 v4).
    pub code_authors: Option<bool>,
    /// Highlight the usages of the symbol at the caret by themselves (SPEC-0295).
    pub highlight_usages_at_caret: Option<bool>,
    /// Terminal shell; an empty string means `$SHELL`.
    pub shell: Option<String>,
    /// Editor font family (SPEC-0150), e.g. `JetBrains Mono`, `Menlo`.
    pub font_family: Option<String>,
    /// Code Style: right margin column (40–400).
    pub right_margin: Option<u32>,
    /// Code Style: whether the editor draws the right margin.
    pub show_right_margin: Option<bool>,
    /// Code Style: indentation of one language (`Default`, `Java`, `Go`, … as listed in `code_style_languages`).
    pub indent: Option<IndentArg>,
    /// Version Control: `merge` or `rebase` for Update Project.
    pub update_method: Option<String>,
    /// Version Control: whether force push (with lease) is allowed at all.
    pub allow_force_push: Option<bool>,
    /// Version Control: protected branches, comma-separated, `*` matches any text.
    pub protected_branches: Option<String>,
    /// `git.ssh.allowClassicKexForAzureDevOps` (ADR-0025 section 1a): `false` makes Git over SSH
    /// to Azure DevOps require a post-quantum key exchange again. An agent can only switch it off;
    /// switching it on is the user's choice in the settings.
    pub git_ssh_allow_classic_kex_for_azure_devops: Option<bool>,
    /// `ssh.allowOwnProxyCommand` (ADR-0025 v5 section 1a): `false` refuses a ProxyCommand of the
    /// user's own again. An agent can only switch it off.
    pub ssh_allow_own_proxy_command: Option<bool>,
    /// Appearance: compact mode (SPEC-0165).
    pub compact_mode: Option<bool>,
    /// Appearance: the startup animation while start-up work runs (SPEC-0355 v2 behaviour 23).
    pub startup_animation: Option<bool>,
    /// Whether the window serves MCP over HTTP on loopback with a token (SPEC-0221 v3): only
    /// `false`; switching it on is the user's choice in Settings.
    pub mcp_http: Option<bool>,
    /// Where problem reports about database systems open (SPEC-0301): an `https://` template with
    /// `{title}` and `{body}`; empty for Ferris IDEA's issue template, `off` for copying only.
    pub database_report_url: Option<String>,
    /// Editor Tabs (SPEC-0059 v9 behaviour 17): the keys of `editor.tabs.*` to change, e.g.
    /// `{"limit": 40, "limit_rule": "close_unused", "close_button": "left"}`; keys may carry the
    /// `editor.tabs.` prefix. An unknown key or value is refused; the limit is clamped to 1–100.
    pub editor_tabs: Option<serde_json::Map<String, serde_json::Value>>,
    /// Project tree: "Compact Middle Packages" (SPEC-0275 v10; on by default): a package in a
    /// source folder that holds nothing but one sub-package shares its row with it.
    pub compact_middle_packages: Option<bool>,
    /// System Settings (SPEC-0337): ⌘Q and the menu ask "Quit Ferris IDEA?" also with nothing
    /// pending (off by default; `quit_ide` and `ferris-idea quit` are never asked).
    pub confirm_quit: Option<bool>,
    /// System Settings (SPEC-0337): a start without a folder opens the last project (on by
    /// default); off shows the Welcome window (SPEC-0355).
    pub reopen_last_project: Option<bool>,
    /// System Settings (SPEC-0337): a project window that loses the focus saves its modified
    /// files as Save All does (off by default).
    pub save_on_frame_deactivation: Option<bool>,
    /// Notifications (SPEC-0337): keep informational notes in the Notifications tool window (on
    /// by default); failures are always kept.
    pub notifications_log_info: Option<bool>,
    /// Appearance (SPEC-0337): the editor colour scheme, one of `Ferris IDEA Dark`, `Ferris IDEA
    /// Light`, `Islands Dark`, `Dark`, `Light`, or empty for the theme's own.
    pub editor_scheme: Option<String>,
    /// Advanced Settings (SPEC-0337 behaviour 5): keys of `ide_settings`' `advanced` list and
    /// their new values, `null` resetting a key to its default, e.g.
    /// `{"project_view.compact_middle_packages": false, "database.report_url": null}`. `ai.*`
    /// keys are the user's and refused.
    pub advanced: Option<serde_json::Map<String, serde_json::Value>>,
    /// Only return the settings as they would be saved (default true).
    pub dry_run: Option<bool>,
    /// Not settable by agents: whether agents and scripts may operate the window is switched only
    /// by the user in Settings (SPEC-0319 behaviour 32). Present only to refuse it by name.
    #[serde(default, alias = "ui.driver.external", alias = "ui_driver")]
    #[schemars(skip)]
    pub ui_driver_external: Option<serde_json::Value>,
}

/// The indentation of one language for `set_ide_settings`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct IndentArg {
    /// Language name as Code Style lists it.
    pub language: String,
    /// Columns per indent level (1–16); the tab width follows it.
    pub indent: u32,
    /// Indent with tabs.
    pub use_tabs: Option<bool>,
}

#[tool_router(router = settings_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The user's IDE settings: editor font family, size and line spacing, what saving does (strip trailing spaces, final line break), the terminal shell, Code Style (right margin, indentation per language), Version Control (Update method, force push, protected branches), System Settings (`settings.system`), Notifications (`settings.notifications`) and the editor scheme (`settings.appearance.editor_scheme`), with the file they are kept in; `advanced` lists the Advanced Settings rows (key, label, description, value, default, modified)."
    )]
    async fn ide_settings(&self) -> Result<CallToolResult, McpError> {
        let file = self.ide_settings_file.clone();
        let settings = file
            .as_deref()
            .map(ferris_idea_core::load_ide_settings)
            .unwrap_or_default();
        json_result(serde_json::json!({
            "file": file.map(|f| f.display().to_string()),
            "advanced": ferris_idea_core::advanced_settings::rows_json(&settings),
            "settings": settings,
        }))
    }

    #[tool(
        description = "Change the user's IDE settings, which hold for every project. Dry run by default: returns the settings as they would be saved; dry_run=false needs the `settings` right, `shell` also the `run` right. Covers editor (font, spacing, folding, hints, usage counts, spelling, grammar, colour scheme, `editor_tabs`), terminal shell, Git (update method, force push, protected branches), SSH security switches (only back to false), project view, start-up and quit, and `advanced` keys as `ide_settings` lists them (null resets; `ai.*` refused). `mcp_http` can only be switched off. Out-of-range values are clamped; AI Assistant settings cannot be changed here. Open windows read the file at their next start."
    )]
    async fn set_ide_settings(
        &self,
        Parameters(args): Parameters<SetIdeSettingsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let file = self
            .ide_settings_file
            .clone()
            .ok_or_else(|| McpError::internal_error("no settings folder", None))?;
        if args.ui_driver_external.is_some() {
            return Err(McpError::invalid_params(
                "invalid: `ui.driver.external` cannot be set by an agent; only the user switches UI automation on in Settings › Tools › AI Assistant (SPEC-0319 behaviour 32). Nothing was changed.",
                Some(serde_json::json!({"code": "invalid", "key": "ui.driver.external"})),
            ));
        }
        let sets_shell = args.shell.is_some();
        let mut s = ferris_idea_core::load_ide_settings(&file);
        if let Some(patch) = &args.editor_tabs {
            s.editor.tabs = s
                .editor
                .tabs
                .patched(patch)
                .map_err(|e| McpError::invalid_params(e, None))?;
        }
        // SPEC-0221 v3 behaviour 9: an agent may close the port, never open it.
        match args.mcp_http {
            Some(false) => s.mcp.http = false,
            Some(true) if !s.mcp.http => {
                return Err(McpError::invalid_params(
                    "mcp_http can only be switched off through MCP; serving MCP over HTTP is the user's choice in Settings › Tools › AI Assistant › \"Serve MCP to local agents over HTTP\" (SPEC-0221). Nothing was changed.",
                    None,
                ));
            }
            _ => {}
        }
        // SPEC-0337 behaviours 2–5, 7.
        if let Some(v) = args.confirm_quit {
            s.system.confirm_quit = v;
        }
        if let Some(v) = args.reopen_last_project {
            s.system.reopen_last_project = v;
        }
        if let Some(v) = args.save_on_frame_deactivation {
            s.system.save_on_frame_deactivation = v;
        }
        if let Some(v) = args.notifications_log_info {
            s.notifications.log_info = v;
        }
        if let Some(v) = &args.editor_scheme {
            const SCHEMES: [&str; 5] = ferris_idea_core::EDITOR_SCHEMES;
            let v = v.trim();
            if !v.is_empty() && !SCHEMES.contains(&v) {
                return Err(McpError::invalid_params(
                    format!(
                        "no editor scheme `{v}`; one of {} or empty for the theme's own",
                        SCHEMES.join(", ")
                    ),
                    None,
                ));
            }
            s.appearance.editor_scheme = v.to_owned();
        }
        if let Some(patch) = &args.advanced {
            for (key, value) in patch {
                let Some(a) = ferris_idea_core::advanced_settings::find(key) else {
                    let keys: Vec<&str> = ferris_idea_core::advanced_settings::ADVANCED
                        .iter()
                        .map(|a| a.key)
                        .collect();
                    return Err(McpError::invalid_params(
                        format!("no advanced setting `{key}`; one of {}", keys.join(", ")),
                        None,
                    ));
                };
                if key.starts_with("ai.") {
                    return Err(McpError::invalid_params(
                        format!(
                            "`{key}` is an AI Assistant setting and cannot be changed through MCP; the user changes it in Settings › Advanced Settings"
                        ),
                        None,
                    ));
                }
                if value.is_null() {
                    a.reset(&mut s);
                } else {
                    let v = a
                        .from_json(value)
                        .map_err(|e| McpError::invalid_params(e, None))?;
                    a.set(&mut s, v)
                        .map_err(|e| McpError::invalid_params(e, None))?;
                }
            }
        }
        if let Some(v) = args.compact_middle_packages {
            s.project_view.compact_middle_packages = v;
        }
        if let Some(v) = &args.database_report_url {
            ferris_idea_database::report::check_template(v)
                .map_err(|e| McpError::invalid_params(e, None))?;
            s.database.report_url = v.trim().to_owned();
        }
        if let Some(v) = args.compact_mode {
            s.appearance.compact_mode = v;
        }
        if let Some(v) = args.startup_animation {
            s.appearance.startup_animation = v;
        }
        if let Some(v) = args.font_size {
            s.editor.font_size = v;
        }
        if let Some(v) = args.line_spacing {
            s.editor.line_spacing = v;
        }
        if let Some(v) = args.ligatures {
            s.editor.ligatures = v;
        }
        if let Some(v) = args.strip_trailing_spaces {
            s.editor.strip_trailing_spaces = v;
        }
        if let Some(v) = args.ensure_line_break_at_end {
            s.editor.ensure_line_break_at_end = v;
        }
        if let Some(v) = args.semantic_highlighting {
            s.editor.semantic_highlighting = v;
        }
        if let Some(v) = args.parameter_hints {
            s.editor.parameter_hints = v;
        }
        if let Some(v) = args.fold_one_line_methods {
            s.editor.fold_one_line_methods = v;
        }
        if let Some(v) = args.fold_imports {
            s.editor.fold_imports = v;
        }
        if let Some(v) = &args.spelling_dictionary {
            s.editor.spelling_dictionary = spelling_codes(v)?;
        }
        // SPEC-0155 v8 behaviour 14: the scope of the grammar check.
        if let Some(g) = &args.grammar {
            if let Some(v) = g.commit_messages {
                s.editor.grammar.commit_messages = v;
            }
            let switches = [g.enabled, g.comments, g.documentation, g.string_literals];
            match g.file_type.as_deref() {
                Some(ty) => {
                    let types = ferris_idea_languages::grazie::grammar_file_types();
                    if !types.contains(&ty) {
                        return Err(McpError::invalid_params(
                            format!(
                                "no file type `{ty}` in the grammar scope; one of {}. Nothing was changed.",
                                types.join(", ")
                            ),
                            None,
                        ));
                    }
                    let mut scope = s.editor.grammar.scope(ty);
                    if let Some(v) = g.enabled {
                        scope.enabled = v;
                    }
                    if let Some(v) = g.comments {
                        scope.comments = v;
                    }
                    if let Some(v) = g.documentation {
                        scope.documentation = v;
                    }
                    if let Some(v) = g.string_literals {
                        scope.string_literals = v;
                    }
                    s.editor.grammar.set_scope(ty, scope);
                }
                None if switches.iter().any(Option::is_some) => {
                    return Err(McpError::invalid_params(
                        "`grammar` switches need a `file_type`. Nothing was changed.",
                        None,
                    ));
                }
                None => {}
            }
        }
        if let Some(v) = &args.folding_arrows {
            s.editor.folding_arrows = match v.as_str() {
                "always" => ferris_idea_core::FoldingArrows::Always,
                "hover" => ferris_idea_core::FoldingArrows::Hover,
                _ => {
                    return Err(McpError::invalid_params(
                        "folding_arrows is always or hover",
                        None,
                    ));
                }
            };
        }
        if let Some(v) = args.config_values {
            s.editor.config_values = v;
        }
        if let Some(v) = args.usage_counts {
            s.editor.usage_counts = v;
        }
        if let Some(v) = args.code_authors {
            s.editor.code_authors = v;
        }
        if let Some(v) = args.highlight_usages_at_caret {
            s.editor.highlight_usages_at_caret = v;
        }
        if let Some(v) = args.usage_counts_above {
            s.editor.usage_counts_above = v;
        }
        if let Some(v) = args.shell {
            s.terminal.shell = Some(v);
        }
        if let Some(v) = args.font_family {
            s.editor.font_family = v;
        }
        if let Some(v) = args.right_margin {
            s.code_style.right_margin = v;
        }
        if let Some(v) = args.show_right_margin {
            s.code_style.show_right_margin = v;
        }
        if let Some(i) = args.indent {
            if !ferris_idea_core::CODE_STYLE_LANGUAGES.contains(&i.language.as_str()) {
                return Err(McpError::invalid_params(
                    format!(
                        "no Code Style language `{}`; one of {}",
                        i.language,
                        ferris_idea_core::CODE_STYLE_LANGUAGES.join(", ")
                    ),
                    None,
                ));
            }
            let current = s.code_style.indent_for(&i.language);
            s.code_style.indents.insert(
                i.language,
                ferris_idea_core::IndentStyle {
                    indent: i.indent,
                    tab: i.indent,
                    use_tabs: i.use_tabs.unwrap_or(current.use_tabs),
                },
            );
        }
        if let Some(v) = args.update_method {
            s.vcs.update_method = match v.as_str() {
                "merge" => ferris_idea_core::UpdateMethod::Merge,
                "rebase" => ferris_idea_core::UpdateMethod::Rebase,
                _ => {
                    return Err(McpError::invalid_params(
                        "update_method is `merge` or `rebase`",
                        None,
                    ));
                }
            };
        }
        if let Some(v) = args.allow_force_push {
            s.vcs.allow_force_push = v;
        }
        if let Some(v) = args.protected_branches {
            s.vcs.protected_branches = v.trim().to_owned();
        }
        match args.git_ssh_allow_classic_kex_for_azure_devops {
            Some(false) => s.git.ssh.allow_classic_kex_for_azure_devops = false,
            Some(true) if !s.git.ssh.allow_classic_kex_for_azure_devops => {
                return Err(McpError::invalid_params(
                    "git_ssh_allow_classic_kex_for_azure_devops can only be switched off through MCP; allowing a classical key exchange is the user's choice in the settings (ADR-0025 section 1a)",
                    None,
                ));
            }
            _ => {}
        }
        match args.ssh_allow_own_proxy_command {
            Some(false) => s.ssh.allow_own_proxy_command = false,
            Some(true) if !s.ssh.allow_own_proxy_command => {
                return Err(McpError::invalid_params(
                    "ssh_allow_own_proxy_command can only be switched off through MCP; running a ProxyCommand Ferris IDEA cannot hold to the post-quantum key exchange is the user's choice in the settings (ADR-0025 section 1a)",
                    None,
                ));
            }
            _ => {}
        }
        let s = s.clamped();
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            // The IDE settings are the user's and hold for every project; the shell is a
            // program Ferris IDEA starts later (SPEC-0053 v8 behaviour 12).
            self.require(ferris_idea_core::Grant::Settings).await?;
            if sets_shell {
                self.require(ferris_idea_core::Grant::Run).await?;
            }
            ferris_idea_core::save_ide_settings(&file, &s)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        }
        json_result(serde_json::json!({ "dry_run": dry_run, "settings": s }))
    }
}
