//! The exchange and keymap tools of the MCP server: importing and exporting Ferris IDEA exchange
//! files, themes, keyboard diagnostics, setting a shortcut and the recent projects. Their own tool
//! router and their own rows of the effects table, the open-files list, the groups and the
//! sources of untrusted text: `build.rs` finds them (ADR-0035). Moved out of `lib.rs` without a
//! change (ROADMAP M8.8).

use crate::effects::{Change, Dry, RECENT_PROJECTS, SETTINGS, ToolEffect, UI, WRITE, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("export_file", &[Change::Files], Dry::None, &[], &[WRITE]),
    tool("import_file", &[Change::Files, Change::Settings, Change::Ide], Dry::DryRun(true), &[], &[WRITE, UI, SETTINGS]),
    tool("keyboard_diagnostics", &[], Dry::None, &[], &[]),
    tool("recent_projects", &[], Dry::None, &[], &[RECENT_PROJECTS]),
    tool("set_shortcut", &[Change::Settings], Dry::None, &[], &[SETTINGS]),
    tool("themes", &[Change::Settings], Dry::None, &[], &[SETTINGS]),
];

/// These tools change only Ferris IDEA's own files (`SPEC-0220` v4 behaviour 11), with the reason.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] =
    &[("import_file", "settings and run configurations")];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("export_file", Group::Files),
    ("import_file", Group::Files),
    ("keyboard_diagnostics", Group::Ide),
    ("recent_projects", Group::Ide),
    ("set_shortcut", Group::Ide),
    ("themes", Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("export_file", &[]),
    ("import_file", &[]),
    ("keyboard_diagnostics", &[]),
    ("recent_projects", &[]),
    ("set_shortcut", &[]),
    ("themes", &[]),
];

/// Arguments of `set_shortcut`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SetShortcutArgs {
    /// Action id, e.g. `SaveAll` (see `keymap_lookup` and `search_everywhere`).
    pub action: String,
    /// The shortcuts (`control alt S`, `control K, control C`); empty removes them; omit with
    /// `reset` for the bundled ones.
    #[serde(default)]
    pub shortcuts: Option<Vec<String>>,
    /// Restore the bundled shortcuts of the action (drops the user's change).
    #[serde(default)]
    pub reset: Option<bool>,
}

/// Arguments of `import_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ImportFileArgs {
    /// The exchange file (`.idcrun`, `.idckeymap`, `.idctheme`, `.idcsources`, `.idcsettings`, or
    /// such a file renamed to `.toml`), workspace-relative or absolute.
    pub path: String,
    /// Dry run (default true); false imports it (needs `write`).
    #[serde(default)]
    pub dry_run: Option<bool>,
    /// Show the preview in the window instead, where the user confirms (MCP over HTTP only).
    #[serde(default)]
    pub show: Option<bool>,
}

/// Arguments of `export_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExportFileArgs {
    /// `run`, `keymap`, `theme`, `sources` or `settings`.
    pub kind: String,
    /// The run configuration to export (kind `run`).
    #[serde(default)]
    pub name: Option<String>,
    /// Connection ids to export (kind `sources`; default all).
    #[serde(default)]
    pub ids: Option<Vec<String>>,
    /// Write the file here (workspace-relative or absolute; needs the `write` right).
    #[serde(default)]
    pub path: Option<String>,
    /// Replace an existing file at `path`.
    #[serde(default)]
    pub overwrite: Option<bool>,
    /// Also return the prefilled GitHub issue URL for sharing; nothing is sent.
    #[serde(default)]
    pub share: Option<bool>,
}

/// Arguments of `keyboard_diagnostics`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct KeyboardDiagnosticsArgs {
    /// How many of the last lines (default 50, at most 500).
    pub lines: Option<usize>,
}

/// Arguments of `themes`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ThemesArgs {
    /// Theme to choose (`Ferris IDEA Dark`, `Ferris IDEA Light`, `Islands Dark`, `Islands Light`, `Dark`
    /// or `Light`, any case); only lists when omitted.
    #[serde(default)]
    pub set: Option<String>,
    /// Switch Sync with OS on or off (SPEC-0131 behaviour 2; needs the `settings` right). Applied
    /// before `set`, so a theme chosen in the same call goes where the new state puts it.
    #[serde(default)]
    pub sync_with_os: Option<bool>,
}

#[tool_router(router = exchange_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Project folders this user opened recently in Ferris IDEA, most recent first, as listed in the window's project popup (folders that no longer exist are left out). They lie outside this workspace, so the tool needs the `recent-projects` right; without it the call is refused with \"not granted\" and the right's name. Every read is written to the local agent log, with the number of folders, never their paths."
    )]
    async fn recent_projects(&self) -> Result<CallToolResult, McpError> {
        // The folders of other projects lie outside the workspace (SPEC-0094 v9 behaviour 23).
        self.require(ferris_idea_core::Grant::RecentProjects)
            .await?;
        let projects = self
            .recent_projects_file
            .as_deref()
            .map(ferris_idea_core::load_recent_projects)
            .unwrap_or_default();
        self.log(
            self.workspace.root(),
            serde_json::json!({
                "time": unix_time(), "tool": "recent_projects", "count": projects.len(),
                "right": ferris_idea_core::Grant::RecentProjects.name(),
            }),
        )?;
        json_result(projects)
    }

    #[tool(
        description = "Change the user's keymap as Settings › Keymap does (needs the `settings` right: the keymap holds for every project): give an action exactly the given shortcuts (keymap notation; an empty list removes them) or restore its bundled shortcuts with `reset`. Saved as the TOML user keymap `keymaps/FerrisIDEA.toml` over this platform's bundled keymap; windows use it when changed there or at their next start. Returns the action's shortcuts and other actions that share the first keystroke. Older file: an older `FerrisIDEA.xml` is read until then and kept as `.bak`."
    )]
    async fn set_shortcut(
        &self,
        Parameters(args): Parameters<SetShortcutArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_ui::keymap::{KeymapFile, Shortcut};
        let invalid = |m: String| McpError::invalid_params(m, None);
        let change = match (args.reset.unwrap_or(false), args.shortcuts) {
            (true, None) => None,
            (false, Some(list)) => Some(
                list.iter()
                    .map(|t| Shortcut::parse_keyboard(t))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| invalid(e.to_string()))?,
            ),
            _ => return Err(invalid("give either `shortcuts` or `reset: true`".into())),
        };
        let file = self.keymap_file.as_ref().ok_or_else(|| {
            McpError::internal_error("no settings folder (HOME is not set)", None)
        })?;
        // The keymap is the user's and holds for every project (SPEC-0053 v8 behaviour 12).
        self.require(ferris_idea_core::Grant::Settings).await?;
        let mut user = KeymapFile::read_user(Some(file));
        user.set_action(&args.action, change);
        user.write(file)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let map = self.user_keymap();
        let shortcuts = map.shortcuts(&args.action);
        let mut conflicts: Vec<String> = Vec::new();
        for s in shortcuts {
            if let Shortcut::Keyboard { first, .. } = s {
                for id in map.actions_for(first, None) {
                    if id != args.action && !conflicts.iter().any(|c| c == id) {
                        conflicts.push(id.to_owned());
                    }
                }
            }
        }
        let shown: Vec<serde_json::Value> = shortcuts
            .iter()
            .map(|s| serde_json::json!({"shortcut": s, "display": s.display(map.macos)}))
            .collect();
        json_result(serde_json::json!({
            "action": args.action, "shortcuts": shown, "conflicts": conflicts,
        }))
    }

    /// Where an import writes and an export reads: this workspace and the server's user files.
    fn format_targets(&self) -> ferris_idea_formats::Targets {
        ferris_idea_formats::Targets {
            root: self.workspace.root().to_path_buf(),
            keymap_file: self.keymap_file.clone(),
            settings_file: self.ide_settings_file.clone(),
            legacy_theme_file: self.theme_file.clone(),
        }
    }

    #[tool(
        description = "Preview or import a Ferris IDEA exchange file. Newer formats, files over 64 KiB, secrets, outside paths or private settings are refused. Dry run unless `dry_run` false, which needs the `write` right for project files and `settings` for IDE settings, keymap and theme. `show` lets the user confirm the preview in the window (HTTP only; `ui` right). Fields: kind, format, envelope, contents, the changes and every problem. Kinds: run configuration, keymap, theme, data sources, settings bundle."
    )]
    async fn import_file(
        &self,
        Parameters(args): Parameters<ImportFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        let path = self.any_path(&args.path);
        if args.show.unwrap_or(false) {
            let Some(window) = self.window.clone() else {
                return Err(McpError::invalid_params(
                    "no window to show the preview: this MCP server runs without the Ferris IDEA window (stdio, `ferris-idea mcp`); use dry_run=false, or `ferris-idea open <file>`",
                    None,
                ));
            };
            // Opening a preview in the user's window is operating it (SPEC-0053 v8).
            self.require(ferris_idea_core::Grant::Ui).await?;
            let (reply, answer) = tokio::sync::oneshot::channel();
            window.show_import(path, reply);
            let project = answer
                .await
                .map_err(|_| McpError::internal_error("the window could not show it", None))?
                .map_err(|e| McpError::invalid_params(e, None))?;
            return json_result(serde_json::json!({ "shown": true, "project": project }));
        }
        let targets = self.format_targets();
        let preview = ferris_idea_formats::preview_file(&path, &targets);
        let mut value = serde_json::to_value(&preview)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        value["can_import"] = serde_json::json!(preview.can_import());
        if args.dry_run.unwrap_or(true) {
            value["dry_run"] = serde_json::json!(true);
            return json_result(value);
        }
        if !preview.problems.is_empty() {
            return Err(McpError::invalid_params(
                format!(
                    "{} has problems; nothing was imported: {}",
                    preview.file,
                    ferris_idea_core::format::problems_text(&preview.problems)
                ),
                None,
            ));
        }
        // Files of the project need `write`; the user's IDE settings, keymap and theme need
        // `settings` (SPEC-0053 v8 behaviour 12).
        let in_project = |c: &ferris_idea_formats::Change| c.target.starts_with('.');
        if preview.changes.is_empty() || preview.changes.iter().any(in_project) {
            self.require(ferris_idea_core::Grant::Write).await?;
        }
        if preview.changes.iter().any(|c| !in_project(c)) {
            self.require(ferris_idea_core::Grant::Settings).await?;
        }
        let written = ferris_idea_formats::apply(&preview, &targets)
            .map_err(|e| McpError::invalid_params(e, None))?;
        value["dry_run"] = serde_json::json!(false);
        value["written"] = serde_json::json!(written);
        json_result(value)
    }

    #[tool(
        description = "Export a Ferris IDEA exchange file of kind `run`, `keymap`, `theme`, `sources` or `settings`. Passwords, secret references, agent rights, secret-named env variables, outside paths and AI, MCP and terminal settings are left out and listed in `left_out`. Returns `text` and a suggested `file_name`; with `path` writes it in the workspace (needs `write`; overwrite only with `overwrite`). `share` adds a prefilled GitHub issue URL; Ferris IDEA sends nothing."
    )]
    async fn export_file(
        &self,
        Parameters(args): Parameters<ExportFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        let selection = ferris_idea_formats::Selection {
            name: args.name.clone(),
            ids: args.ids.clone(),
        };
        let out = ferris_idea_formats::export(&args.kind, &selection, &self.format_targets())
            .map_err(|e| McpError::invalid_params(e, None))?;
        let mut value = serde_json::to_value(&out)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        if args.share.unwrap_or(false) {
            let name = args.name.clone().unwrap_or_else(|| {
                out.file_name
                    .rsplit_once('.')
                    .map_or(out.file_name.clone(), |(s, _)| s.to_owned())
            });
            let (url, whole) = ferris_idea_formats::share_url(&args.kind, &name, &out.text);
            value["share_url"] = serde_json::json!(url);
            value["share_contains_file"] = serde_json::json!(whole);
        }
        if let Some(p) = &args.path {
            // An agent writes files inside the workspace only (SPEC-0053 v8 behaviour 13).
            let inside = Path::new(p);
            if inside.is_absolute()
                || inside
                    .components()
                    .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
            {
                return Err(McpError::invalid_params(
                    format!("{p} is not inside the workspace"),
                    None,
                ));
            }
            if self.workspace.root().join(inside).exists() && !args.overwrite.unwrap_or(false) {
                return Err(McpError::invalid_params(
                    format!("{p} exists; pass overwrite=true to replace it"),
                    None,
                ));
            }
            self.require(ferris_idea_core::Grant::Write).await?;
            let file = self.resolve_new(p)?;
            // An overwritten file open in an editor (SPEC-0220 v2 behaviour 9).
            self.refuse_unsaved([file.as_path()])?;
            std::fs::write(&file, &out.text)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            value["written"] = serde_json::json!(file.display().to_string());
        }
        json_result(value)
    }

    #[tool(
        description = "Keyboard diagnostics log: while the mode `Keyboard Diagnostics` is on in a Ferris IDEA window (Help › Diagnostics, or Find Action), every keystroke the window receives is logged. Returns the log's path, whether it exists and its last `lines` lines (default 50, at most 500), each with its fields. Fields: with key, character (typed text hidden), modifiers, the US key a layout key stands in for, the keymap stroke, the bound actions, the action that ran and the focus."
    )]
    async fn keyboard_diagnostics(
        &self,
        Parameters(args): Parameters<KeyboardDiagnosticsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dir = self
            .log_dir
            .clone()
            .ok_or_else(|| McpError::internal_error("no log folder (HOME is not set)", None))?;
        let path = dir.join(ferris_idea_core::logs::KEYBOARD_LOG);
        let n = args.lines.unwrap_or(50).clamp(1, 500);
        let entries: Vec<serde_json::Value> = ferris_idea_core::logs::tail(&path, n)
            .iter()
            .map(|line| {
                let mut parts = line.split('\t');
                let mut entry = serde_json::Map::new();
                entry.insert("time".into(), parts.next().unwrap_or_default().into());
                entry.insert("event".into(), parts.next().unwrap_or_default().into());
                for field in parts {
                    if let Some((k, v)) = field.split_once('=') {
                        entry.insert(k.into(), v.into());
                    }
                }
                serde_json::Value::Object(entry)
            })
            .collect();
        json_result(serde_json::json!({
            "path": path.display().to_string(),
            "exists": path.exists(),
            "entries": entries,
        }))
    }

    #[tool(
        description = "List the bundled themes (`dark`, `brand`), the chosen and shown one, the chosen theme's UI `metrics`, and Sync with OS with its preferred dark and light themes. `set` chooses a theme; while Sync with OS is on it becomes the preferred theme of its kind (`saved_as` says which). `sync_with_os` switches syncing, applied before `set`. Changes need the `settings` right and hold for every project; the window serving the call switches at once, a window started later at its start. Themes: `Ferris IDEA Dark` default, `Ferris IDEA Light`, `Islands Dark`/`Light`, `Dark`, `Light`, `Darcula`, `High Contrast`, `Catppuccin Latte`/`Mocha`, `Dracula`, `GitHub Dark`/`Light`, `Gruvbox Dark`, `Nord`, `One Dark`, `Solarized Dark`/`Light`, `Tokyo Night`."
    )]
    async fn themes(
        &self,
        Parameters(args): Parameters<ThemesArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_ui::theme::ThemeId;
        let theme = match &args.set {
            Some(name) => Some(ThemeId::from_name(name).ok_or_else(|| {
                let known: Vec<&str> = ThemeId::ALL.iter().map(|t| t.name()).collect();
                McpError::invalid_params(
                    format!("unknown theme `{name}` ({})", known.join(", ")),
                    None,
                )
            })?),
            None => None,
        };
        let mut saved_as = None;
        if theme.is_some() || args.sync_with_os.is_some() {
            let file = self.ide_settings_file.as_ref().ok_or_else(|| {
                McpError::internal_error("no settings folder (HOME is not set)", None)
            })?;
            // The theme is the user's choice for every project (SPEC-0053 v8 behaviour 12).
            self.require(ferris_idea_core::Grant::Settings).await?;
            let io = |e: std::io::Error| McpError::internal_error(e.to_string(), None);
            if let Some(on) = args.sync_with_os {
                let before = ferris_idea_core::load_ide_settings(file);
                let mut s = before.clone();
                s.appearance.sync_with_os = on;
                ferris_idea_core::save_ide_changes(file, &before, &s).map_err(io)?;
            }
            if let Some(theme) = theme {
                let before = ferris_idea_core::load_ide_settings(file);
                let mut s = before.clone();
                if s.appearance.sync_with_os {
                    // While the theme follows the system, a chosen theme becomes the preferred
                    // theme of its kind, as in the window's popup (SPEC-0131 behaviour 3).
                    if theme.is_dark() {
                        s.appearance.dark_theme = theme.name().into();
                        saved_as = Some("dark_theme");
                    } else {
                        s.appearance.light_theme = theme.name().into();
                        saved_as = Some("light_theme");
                    }
                    ferris_idea_core::save_ide_changes(file, &before, &s).map_err(io)?;
                } else {
                    // `appearance.theme` of the IDE settings (SPEC-0303 behaviour 14).
                    ferris_idea_core::save_chosen_theme(
                        file,
                        self.theme_file.as_deref(),
                        theme.name(),
                    )
                    .map_err(io)?;
                    saved_as = Some("theme");
                }
            }
            // A window that serves this call shows the choice at once, as its theme popup does
            // (SPEC-0060 v15.1 behaviour 18).
            if let Some(window) = self.window.clone() {
                let (reply, answer) = tokio::sync::oneshot::channel();
                window.take_saved_theme(reply);
                let _ = answer.await;
            }
        }
        // A missing or unknown choice means the default, Ferris IDEA Dark (SPEC-0060 v6).
        let saved = match &self.ide_settings_file {
            Some(f) => ferris_idea_core::chosen_theme(f, self.theme_file.as_deref()),
            None => self
                .theme_file
                .as_deref()
                .and_then(ferris_idea_core::load_theme),
        };
        let chosen = ThemeId::from_saved(saved.as_deref());
        let appearance = self
            .ide_settings_file
            .as_deref()
            .map(ferris_idea_core::load_ide_settings)
            .unwrap_or_default()
            .appearance;
        // A preferred name that is no bundled theme gives the default of its kind (SPEC-0131
        // behaviour 2).
        let dark_theme =
            ThemeId::from_name(&appearance.dark_theme).unwrap_or(ThemeId::FerrisIdeaDark);
        let light_theme =
            ThemeId::from_name(&appearance.light_theme).unwrap_or(ThemeId::FerrisIdeaLight);
        let themes: Vec<serde_json::Value> = ThemeId::ALL
            .iter()
            .map(|t| {
                serde_json::json!({ "name": t.name(), "dark": t.is_dark(), "brand": t.is_brand() })
            })
            .collect();
        // Metrics of trees, tabs and menus in the chosen theme (SPEC-0154).
        let ui = ferris_idea_ui::theme::UiTheme::for_theme(chosen);
        let metrics = ferris_idea_ui::metrics::ThemeMetrics::of(&ui);
        // SPEC-0165: the same metrics in compact mode.
        let compact = ferris_idea_ui::metrics::ThemeMetrics::of_density(&ui, true);
        let shown = (!appearance.sync_with_os).then(|| chosen.name());
        json_result(serde_json::json!({
            "themes": themes, "chosen": chosen.name(), "default": ThemeId::DEFAULT.name(),
            "sync_with_os": appearance.sync_with_os, "dark_theme": dark_theme.name(),
            "light_theme": light_theme.name(), "shown": shown, "saved_as": saved_as,
            "metrics": metrics, "compact_metrics": compact,
        }))
    }
}
