//! The window tools of the MCP server: window layouts and tool windows. Moved out of `lib.rs`
//! without a change (ROADMAP M8.8).

use crate::*;

/// The window tools split into one capability per operation (`SPEC-0361` v3.3 behaviours 25,
/// 32): `window_layouts` of this module and `editor_tabs` and `project_tree` of
/// `window_state_tools`. `list` is the call without `action` and needs no right.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{Bound, bound, split};
    use crate::effects::{Change as C, Dry, SETTINGS, UI, WRITE};
    const fn view(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[C::Ide], Dry::None, &[], &[UI])
    }
    const fn named(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[C::Settings], Dry::DryRun(true), &[], &[SETTINGS])
    }
    const fn written(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[C::Files, C::Settings], Dry::DryRun(true), &[], &[WRITE, SETTINGS])
    }
    &[
        split("editor_tabs", "action", &[
            bound("list", None, &[], Dry::None, &[], &[]),
            view("open"),
            view("activate"),
            view("close"),
            view("close_others"),
            view("close_all"),
            view("pin"),
            view("unpin"),
            view("reopen_closed"),
            view("split_right"),
            view("split_down"),
            view("move_to_group"),
            view("unsplit_all"),
        ]),
        split("project_tree", "action", &[
            bound("list", None, &[], Dry::None, &[], &[]),
            view("expand"),
            view("collapse"),
            view("select"),
            view("expand_all"),
            view("collapse_all"),
            bound("compact", Some("compact"), &[C::Settings], Dry::None, &[], &[SETTINGS]),
        ]),
        split("window_layouts", "action", &[
            bound("list", None, &[], Dry::None, &[], &[]),
            named("save"),
            named("rename"),
            named("delete"),
            written("apply"),
            written("restore"),
        ]),
    ]
};

#[tool_router(router = window_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The user's named tool window layouts, shared by all projects. `action`: `list` (default) returns the layouts and the selected one; `save` stores the workspace layout with `shown` and `active_window` as new layout `name` (or into the selected one); `apply` (`Default` for the default) and `restore` write a layout to the workspace's layout file, used by a running window at its next start; `rename`; `delete` (not the selected one). Names: 1 to 64 characters, no `/`, `\\` or control characters, not `Default`, unique ignoring case. Every action but `list` is a dry run unless `dry_run: false`; then save, rename and delete need the `settings` right, apply and restore the `write` right."
    )]
    pub(crate) async fn window_layouts(
        &self,
        Parameters(args): Parameters<WindowLayoutsArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_ui::tool_windows::{LAYOUT_FILE, Layout, ToolWindow};
        use ferris_idea_ui::window_layouts::{
            Applied, Arrangement, DEFAULT_TITLE, LayoutError, Layouts, MAX_LAYOUTS, MAX_NAME,
            Problem,
        };
        let invalid = |m: String| McpError::invalid_params(m, None);
        let file = self.window_layouts_file.clone().ok_or_else(|| {
            McpError::internal_error("no settings folder (HOME is not set)", None)
        })?;
        let root = self.workspace.root();
        let ids = |ws: &[ToolWindow]| ws.iter().map(|w| w.id()).collect::<Vec<_>>();
        let listing = |l: &Layouts| {
            let layouts: Vec<serde_json::Value> = l
                .saved()
                .map(|(name, a)| {
                    let windows: Vec<serde_json::Value> = ToolWindow::ALL
                        .into_iter()
                        .map(|w| {
                            serde_json::json!({
                                "id": w.id(),
                                "side": a.layout.side(w).name(),
                                "placement": a.layout.placement(w).name(),
                                "order": a.layout.position(w),
                                "size": a.layout.size(w),
                                "mode": a.layout.mode(w).id(),
                                "removed": a.layout.removed(w),
                            })
                        })
                        .collect();
                    serde_json::json!({
                        "name": name,
                        "selected": l.selected() == Some(name),
                        "shown": ids(&a.shown),
                        "active_window": a.active.map(|w| w.id()),
                        "stripes": a.layout.stripes,
                        "windows": windows,
                    })
                })
                .collect();
            serde_json::json!({
                "file": file.display().to_string(),
                "selected": l.selected_title(),
                "layouts": layouts,
                "skipped": l.skipped,
                "problem": l.problem.as_ref().map(Problem::message),
                "limits": { "name_characters": MAX_NAME, "layouts": MAX_LAYOUTS },
            })
        };
        let action = args.action.as_deref().unwrap_or("list");
        if action == "list" {
            return json_result(listing(&Layouts::load(&file)));
        }
        // What `save` saves: the workspace's saved layout with the windows the caller names.
        let arrangement = if action == "save" {
            let mut shown = Vec::new();
            for id in args.shown.as_deref().unwrap_or_default() {
                shown.push(
                    ToolWindow::from_id(id)
                        .ok_or_else(|| invalid(format!("unknown tool window `{id}`")))?,
                );
            }
            let active = match args.active_window.as_deref() {
                None => None,
                Some(id) => {
                    let w = ToolWindow::from_id(id)
                        .ok_or_else(|| invalid(format!("unknown tool window `{id}`")))?;
                    if !shown.contains(&w) {
                        return Err(invalid(format!(
                            "`active_window` {id} is not one of `shown`"
                        )));
                    }
                    Some(w)
                }
            };
            Some(Arrangement::new(&Layout::load(root), &shown, active))
        } else {
            None
        };
        let name = || {
            args.name
                .as_deref()
                .ok_or_else(|| invalid(format!("`{action}` needs `name`")))
        };
        let applied_json = |a: &Applied| {
            serde_json::json!({
                "selected": a.name.as_deref().unwrap_or(DEFAULT_TITLE),
                "writes": LAYOUT_FILE,
                "shown": a.shown.as_deref().map(ids),
                "active_window": a.active.map(|w| w.id()),
            })
        };
        // The change on the layouts as they are read; also what a dry run reports.
        let change = |l: &mut Layouts| -> Result<(serde_json::Value, Option<Applied>), McpError> {
            if let Some(problem @ Problem::Newer(_)) = &l.problem {
                return Err(invalid(problem.message()));
            }
            let refused = |e: LayoutError| invalid(e.to_string());
            Ok(match action {
                "save" => {
                    let arrangement = arrangement
                        .clone()
                        .unwrap_or_else(|| Arrangement::new(&Layout::default(), &[], None));
                    let (saved, new) = match args.name.as_deref() {
                        Some(n) => (l.save_new(n, arrangement).map_err(refused)?, true),
                        None => (l.save_changes(arrangement).map_err(refused)?, false),
                    };
                    (serde_json::json!({ "saved": saved, "new": new }), None)
                }
                "apply" => {
                    let a = l.select(Some(name()?)).map_err(refused)?;
                    (applied_json(&a), Some(a))
                }
                "restore" => {
                    let a = l.current();
                    (applied_json(&a), Some(a))
                }
                "rename" => {
                    let old = name()?;
                    let new = args
                        .new_name
                        .as_deref()
                        .ok_or_else(|| invalid("`rename` needs `new_name`".into()))?;
                    let renamed = l.rename(old, new).map_err(refused)?;
                    (
                        serde_json::json!({ "renamed": old.trim(), "to": renamed, "unchanged": renamed.is_none() }),
                        None,
                    )
                }
                "delete" => {
                    let deleted = l.delete(name()?).map_err(refused)?;
                    (serde_json::json!({ "deleted": deleted }), None)
                }
                other => {
                    return Err(invalid(format!(
                        "unknown action `{other}`: list, save, apply, restore, rename or delete"
                    )));
                }
            })
        };
        if args.dry_run.unwrap_or(true) {
            let mut layouts = Layouts::load(&file);
            let (would, _) = change(&mut layouts)?;
            let mut answer = listing(&Layouts::load(&file));
            answer["dry_run"] = serde_json::json!(true);
            answer["would"] = would;
            return json_result(answer);
        }
        // The named layouts are the user's own, for every project; applying one writes the
        // project's tool window layout (SPEC-0053 v8 behaviours 12 and 13).
        let user_file_only = matches!(action, "save" | "rename" | "delete");
        if user_file_only {
            self.require(ferris_idea_core::Grant::Settings).await?;
        } else {
            self.require(ferris_idea_core::Grant::Write).await?;
        }
        // Read again: the user may have been asked, and a window may have saved meanwhile.
        let mut layouts = Layouts::load(&file);
        let before = layouts.clone();
        let (done, applied) = change(&mut layouts)?;
        if !user_file_only && layouts != before {
            self.require(ferris_idea_core::Grant::Settings).await?;
        }
        if let Some(applied) = &applied {
            applied
                .layout
                .save(root)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        }
        if layouts != before {
            layouts
                .save(&file)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        }
        self.log(
            root,
            serde_json::json!({
                "time": unix_time(), "tool": "window_layouts", "action": action,
                "name": args.name, "new_name": args.new_name,
            }),
        )?;
        let mut answer = listing(&Layouts::load(&file));
        answer["dry_run"] = serde_json::json!(false);
        answer["done"] = done;
        json_result(answer)
    }

    #[tool(
        description = "The workspace's tool window layout. Returns each tool window (id, title, side, placement, order, split, view mode, stripe button, header, actions, defaults), the stripes, Project view extra nodes, main toolbar buttons and More tool windows entries; with `width` and `height` (and `shown`) the laid-out frame. Changes: `move` with `side` (and `split` for the second half), `set_mode` with `mode`, `remove`/`restore` a stripe button, `stripes`, `restore_default`. One window per placement: a later `shown` id replaces an earlier one (`replaced`); `split_shown` shows windows in the other half like ⌥-click. Saved in `.ferris-idea/tool-windows.json`; a running window uses it at its next start."
    )]
    pub(crate) async fn tool_windows(
        &self,
        Parameters(args): Parameters<ToolWindowsArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_ui::tool_windows::{Layout, Placement, Side, ToolWindow, ViewMode};
        let root = self.workspace.root();
        let mut layout = Layout::load(root);
        let mut changed = false;
        let window_of = |id: &str| {
            ToolWindow::from_id(id).ok_or_else(|| {
                McpError::invalid_params(format!("unknown tool window `{id}`"), None)
            })
        };
        // Restore Default Layout (SPEC-0167 v5 behaviour 17).
        if args.restore_default == Some(true) {
            changed |= layout.restore_default();
        }
        if let Some(id) = &args.r#move {
            let window = window_of(id)?;
            let side = args
                .side
                .as_deref()
                .and_then(Side::from_name)
                .ok_or_else(|| {
                    McpError::invalid_params("`side` must be left, bottom or right", None)
                })?;
            // SPEC-0061 v7 behaviour 46: the second half with `split`.
            changed |= layout.place(window, Placement::new(side, args.split.unwrap_or(false)));
        }
        if let Some(id) = &args.set_mode {
            let window = window_of(id)?;
            let mode = args
                .mode
                .as_deref()
                .and_then(ViewMode::from_id)
                .ok_or_else(|| {
                    McpError::invalid_params(
                        "`mode` must be docked, unpinned, undocked, float or window",
                        None,
                    )
                })?;
            changed |= layout.set_mode(window, mode);
        }
        if let Some(id) = &args.remove {
            changed |= layout.remove(window_of(id)?);
        }
        if let Some(id) = &args.restore {
            changed |= layout.restore(window_of(id)?);
        }
        if let Some(stripes) = args.stripes {
            changed |= layout.stripes != stripes;
            layout.stripes = stripes;
        }
        // The size of a tool window as dragging its edge sets it (SPEC-0061 v6 behaviour 34).
        if let Some(id) = &args.resize {
            let window = ToolWindow::from_id(id).ok_or_else(|| {
                McpError::invalid_params(format!("unknown tool window `{id}`"), None)
            })?;
            let size = args
                .size
                .ok_or_else(|| McpError::invalid_params("`resize` needs `size`", None))?;
            let before = layout.size(window);
            if size <= 0.0 {
                layout.clear_size(window);
            } else {
                layout.set_size(window, size);
            }
            changed |= layout.size(window) != before;
        }
        if changed {
            self.require(ferris_idea_core::Grant::Write).await?;
            layout
                .save(root)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        }
        // Stripe groups and positions, header actions and views (SPEC-0061 v4 behaviour 17).
        let stripe_of = |w: ToolWindow| -> (&'static str, &'static str, usize) {
            for stripe in [Side::Left, Side::Right] {
                let g = layout.stripe(stripe);
                for (name, group) in [("top", &g.top), ("split", &g.split), ("foot", &g.foot)] {
                    if let Some(i) = group.iter().position(|x| *x == w) {
                        return (stripe.name(), name, i);
                    }
                }
            }
            // A removed window has no button (SPEC-0061 v7 behaviour 40).
            ("none", "none", 0)
        };
        let header_height = {
            let saved = match &self.ide_settings_file {
                Some(f) => ferris_idea_core::chosen_theme(f, self.theme_file.as_deref()),
                None => self
                    .theme_file
                    .as_deref()
                    .and_then(ferris_idea_core::load_theme),
            };
            let theme = ferris_idea_ui::theme::ThemeId::from_saved(saved.as_deref());
            ferris_idea_ui::metrics::ThemeMetrics::of(&ferris_idea_ui::theme::UiTheme::for_theme(
                theme,
            ))
            .header
            .height
        };
        let windows: Vec<serde_json::Value> = ToolWindow::ALL
            .iter()
            .map(|w| {
                let (stripe, group, index) = stripe_of(*w);
                // The header per window (SPEC-0061 v5 behaviour 20).
                let h = w.header();
                let header = serde_json::json!({
                    "shared": h.shared, "height": header_height, "title": h.title,
                    "content_tabs": h.content_tabs, "toolbar": h.toolbar, "actions": h.actions,
                    // SPEC-0061 v6 behaviours 24 to 26: header buttons, toolbar row, line.
                    "buttons": h.buttons, "toolbar_row": !h.toolbar.is_empty(), "line": h.line,
                });
                let views: Vec<&str> = if *w == ToolWindow::Project {
                    vec!["Project", "Project Files"]
                } else {
                    Vec::new()
                };
                serde_json::json!({
                    "size": layout.size(*w),
                    "id": w.id(), "title": w.title(), "side": layout.side(*w).name(),
                    "order": layout.position(*w), "default_side": w.default_side().name(),
                    "action": w.action(), "icon": w.stripe_icon(),
                    "stripe": stripe, "stripe_group": group, "stripe_index": index,
                    "header_actions": h.actions, "views": views, "header": header,
                    // SPEC-0061 v7 behaviour 46.
                    "placement": layout.placement(*w).name(), "split": layout.placement(*w).split,
                    "mode": layout.mode(*w).id(), "removed": layout.removed(*w),
                    "bounds": layout.bounds(*w).map(|r| [r.x, r.y, r.w, r.h]),
                    // SPEC-0061 v10 behaviour 56.
                    "default_placement": w.default_placement().name(),
                    "on_sidebar": !layout.removed(*w),
                    "on_sidebar_by_default": w.on_sidebar_by_default(),
                    "alt_click": layout.other_half(*w).name(),
                })
            })
            .collect();
        // The Project view's extra top-level nodes (SPEC-0061 v4 behaviour 16).
        let scratches = ferris_idea_core::user_config_dir().map(|d| d.join("scratches"));
        let consoles = root.join(".ferris-idea/consoles");
        let files = self.workspace.files().unwrap_or_default();
        let project_view = serde_json::json!({
            "external_libraries": ferris_idea_core::library_entries(&ferris_idea_core::read_project(root, &files)),
            "scratches_and_consoles": {
                "scratches": scratches.filter(|d| d.is_dir()).map(|d| d.display().to_string()),
                "database_consoles": consoles.is_dir().then(|| consoles.display().to_string()),
            },
        });
        // The laid-out frame for a window size (SPEC-0061 v4 behaviour 17).
        let frame = match (args.width, args.height) {
            (Some(width), Some(height)) => {
                let shown: Vec<ToolWindow> = args
                    .shown
                    .clone()
                    .unwrap_or_else(|| vec!["project".into()])
                    .iter()
                    .filter_map(|id| ToolWindow::from_id(id))
                    .collect();
                {
                    let saved = match &self.ide_settings_file {
                        Some(f) => ferris_idea_core::chosen_theme(f, self.theme_file.as_deref()),
                        None => self
                            .theme_file
                            .as_deref()
                            .and_then(ferris_idea_core::load_theme),
                    };
                    let theme = ferris_idea_ui::theme::ThemeId::from_saved(saved.as_deref());
                    let split_shown: Vec<ToolWindow> = args
                        .split_shown
                        .clone()
                        .unwrap_or_default()
                        .iter()
                        .map(|id| window_of(id))
                        .collect::<Result<_, _>>()?;
                    // Names under the buttons make the stripes wider (SPEC-0061 v28 behaviour 75).
                    let names = self
                        .ide_settings_file
                        .as_deref()
                        .map(ferris_idea_core::load_ide_settings)
                        .unwrap_or_default()
                        .appearance
                        .button_names;
                    Some(tool_window_frame(
                        theme,
                        &layout,
                        &shown,
                        &split_shown,
                        names,
                        width,
                        height,
                    ))
                }
            }
            _ => None,
        };
        // The buttons right of the run configuration and the more-actions menu (SPEC-0061 v5
        // behaviour 20).
        let more: Vec<serde_json::Value> = ferris_idea_ui::menus::RUN_WIDGET_MORE
            .iter()
            .map(|e| match e {
                ferris_idea_ui::menus::Entry::Action(label, action) => {
                    serde_json::json!({"label": label, "action": action})
                }
                _ => serde_json::json!({"separator": true}),
            })
            .collect();
        // The Settings button's menu (SPEC-0061 v6 behaviour 28).
        let settings: Vec<serde_json::Value> = ferris_idea_ui::menus::SETTINGS_BUTTON_MENU
            .iter()
            .map(|e| match e {
                ferris_idea_ui::menus::Entry::Action(label, action) => {
                    serde_json::json!({"label": label, "action": action})
                }
                _ => serde_json::json!({"separator": true}),
            })
            .collect();
        let main_toolbar = serde_json::json!({
            "right": ferris_idea_ui::menus::MAIN_TOOLBAR_RIGHT, "more_actions": more,
            "settings_menu": settings,
            "run_widget_without_configuration": "Current File",
        });
        // The More tool windows popup (SPEC-0061 v7 behaviour 41): every tool window by title;
        // the window lists only those that exist.
        let more: Vec<serde_json::Value> =
            ferris_idea_ui::tool_windows::more_tool_windows(&ToolWindow::ALL)
                .into_iter()
                .map(|w| {
                    serde_json::json!({
                        "id": w.id(), "title": w.title(), "action": w.action(),
                        "icon": w.icon(), "removed": layout.removed(w),
                        "on_sidebar": !layout.removed(w),
                    })
                })
                .collect();
        json_result(serde_json::json!({
            "windows": windows, "stripes": layout.stripes, "changed": changed,
            "project_view": project_view, "frame": frame, "main_toolbar": main_toolbar,
            "more_tool_windows": more,
            // SPEC-0061 v10 behaviours 49, 54 and 56.
            "one_per_placement": true,
            "layout_version": ferris_idea_ui::tool_windows::LAYOUT_VERSION,
            "migrated": layout.migrated,
        }))
    }
}
