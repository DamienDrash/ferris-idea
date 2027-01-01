//! Drawing the project tree panel, the main toolbar and the tool window stripes of the workbench.
//! Moved out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::answer::does;
use super::bars::{HALVES_LINE, HeaderWords, label_lines, with_word};
use super::*;
use crate::button_names::{Label, window_name};
use crate::held_back::{self, Held};
use ferris_idea_i18n::t;

/// What a header button with the action `id` says.
fn header_button_says(test_id: &str, name: String, id: &str, enabled: bool) -> Semantics {
    let said = Semantics::new(Role::Button)
        .name(name)
        .test_id(test_id)
        .enabled(enabled)
        .keyboard_shortcut(crate::keymaps::label(id))
        .action(AxAction::Click);
    does(said, id)
}

/// Width and height of a side bar button, then x, y, width and height of its highlight: the theme's
/// without a `label`, else as high as its lines.
fn button_frame(
    s: &ferris_idea_ui::metrics::StripeMetrics,
    left: bool,
    label: Option<&Label>,
) -> [f32; 6] {
    match label {
        None => {
            let [x, y, w, h] = s.highlight(left);
            [s.button[0], s.button[1], x, y, w, h]
        }
        Some(label) => {
            let (w, h) = (s.bar_width(true), label.height(s.icon));
            [w, h, 1., 1., w - 2., h - 2.]
        }
    }
}

/// Icon and lines below each other, or the icon alone in the middle.
fn button_column(d: gpui::Stateful<gpui::Div>, named: bool) -> gpui::Stateful<gpui::Div> {
    let d = d.flex().items_center();
    if named {
        let [over, under] = Label::space();
        d.flex_col().pt(px(over - 1.)).gap(px(under))
    } else {
        d.justify_center()
    }
}

impl WorkbenchView {
    pub(super) fn tree_panel(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::project_tree_style::{folder_role_icon, folder_role_tint};
        let p = Palette::current();
        let rows = self.tree.rows();
        // Files with errors and the folders above them are underlined (SPEC-0059 v4 behaviour 10).
        let problem_rows = self.tree.problem_flags(&rows, &self.problem_files(cx));
        let error_color = problem_mark_color();
        // Every selected row is highlighted (SPEC-0275 v3 behaviour 24).
        let chosen: std::collections::HashSet<usize> = self.tree.selection().into_iter().collect();
        // Blue while the tree has focus, grey otherwise (OBS-0007, item 6).
        let selection = if self.tree_focus.is_focused(window) {
            c(p.tree_selection)
        } else {
            c(p.tree_selection_inactive)
        };
        let hover = c(p.tree_hover);
        let root_path = chrome::root_label(
            &self.root,
            std::env::var_os("HOME").map(PathBuf::from).as_deref(),
            self.remote_folders().as_ref(),
        );
        let list = uniform_list(
            "project-tree",
            rows.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                range
                    .map(|i| {
                        let row = rows[i].clone();
                        let chevron = match (row.dir, row.expanded) {
                            (false, _) => None,
                            (true, true) => Some("general/chevronDown"),
                            (true, false) => Some("general/chevronRight"),
                        };
                        // Folders of Maven and Gradle modules show their role (SPEC-0048 v3
                        // behaviour 10).
                        let info = this.tree.folder_info(row.id).cloned();
                        let role_icon = info.as_ref().map(|i| folder_role_icon(i.role));
                        let module = info.as_ref().is_some_and(|i| {
                            i.role == ferris_idea_core::buildtools::FolderRole::Module
                        });
                        let module_name = info.as_ref().and_then(|i| i.module_name.clone());
                        let tint = info.as_ref().and_then(|i| folder_role_tint(i.role));
                        // The extra nodes have their own icons (SPEC-0061 v4 behaviour 16).
                        let kind = if let Some(key) = row.kind.icon() {
                            key
                        } else if let Some(key) = role_icon {
                            key
                        } else if row.dir && this.tree.is_package(row.id) {
                            // A package in a source or test folder (SPEC-0275 v25 behaviour 30).
                            "nodes/package"
                        } else if row.dir {
                            "nodes/folder"
                        } else {
                            this.icon_of(this.tree.path(row.id), cx)
                        };
                        // An overridden file's icon carries the mark (SPEC-0004 v6 behaviour 15).
                        let overridden = !row.dir
                            && row.kind == crate::project_tree::NodeKind::File
                            && this.file_type_overridden(this.tree.path(row.id));
                        let id = row.id;
                        // A deleted item that can be brought back (SPEC-0275 v32 behaviour 52).
                        let struck = this.tree.is_deleted(id);
                        let name_color =
                            if row.dir || row.kind != crate::project_tree::NodeKind::File {
                                None
                            } else {
                                this.file_color(this.tree.path(id))
                            };
                        let arrow = div().id(("arrow", id)).size(px(16.)).flex_none();
                        let arrow = match chevron {
                            Some(key) => arrow.child(icon(key)),
                            None => arrow,
                        };
                        // Row metrics of the theme and Jewel's tree (SPEC-0154 behaviour 1); the
                        // row spans the list's width inside its 12 px margins and the chevron
                        // starts at the selection's edge, 19 per level (SPEC-0061 v6 behaviour
                        // 31, OBS-0020).
                        crate::metrics::tree_row(id, row.depth)
                            .w_full()
                            .pl(px(row.depth as f32 * ferris_idea_ui::metrics::TREE_INDENT))
                            .when_some(tint.filter(|_| !chosen.contains(&id)), |d, t| d.bg(t))
                            .when(chosen.contains(&id), |d| d.bg(selection))
                            .when(!chosen.contains(&id), |d| d.hover(|s| s.bg(hover)))
                            .relative()
                            // A row can be dragged to the Remote Host list (upload), and a folder
                            // takes an entry of that list (download; `SPEC-0253` v4 behaviour
                            // 10). For agents the row only selects or opens; a drop on a folder
                            // writes into it from a host (`SPEC-0319` v8 behaviour 16c).
                            .map(|d| {
                                let path = this.tree.path(id).to_path_buf();
                                // Scratches and libraries lie outside the project: an id of
                                // their own, or they would take the project folder's.
                                let test_id = match path.strip_prefix(&this.root) {
                                    Ok(rel) => format!("project-row-{}", rel.display()),
                                    Err(_) => {
                                        format!(
                                            "project-extra-{}",
                                            this.tree.id_name(id, &row.name)
                                        )
                                    }
                                };
                                let ghost = row.name.clone();
                                let d = d
                                    .when(!struck, |d| {
                                        d.on_drag(
                                            crate::remote_view::ProjectDrag(path.clone()),
                                            move |_, _, _, cx| {
                                                let name = ghost.clone();
                                                cx.new(|_| crate::remote_view::DragGhost(name))
                                            },
                                        )
                                    })
                                    .semantics(
                                        crate::semantics::Semantics::new(
                                            crate::semantics::Role::TreeItem,
                                        )
                                        .name(if struck {
                                            super::struck_row::row_name(&row.name)
                                        } else {
                                            row.name.clone()
                                        })
                                        .test_id(test_id)
                                        .effects(&[crate::semantics::Effect::None])
                                        .drops(
                                            if row.dir {
                                                &[
                                                    crate::semantics::Effect::Write,
                                                    crate::semantics::Effect::Ssh,
                                                ][..]
                                            } else {
                                                &[crate::semantics::Effect::None][..]
                                            },
                                        ),
                                    );
                                if !row.dir {
                                    return d;
                                }
                                d.drag_over::<crate::remote_view::RemoteDrag>(move |s, _, _, _| {
                                    s.bg(hover)
                                })
                                .on_drop(cx.listener(
                                    move |this, drag: &crate::remote_view::RemoteDrag, _, cx| {
                                        this.remote_download(drag.clone(), path.clone(), cx);
                                    },
                                ))
                            })
                            .children(crate::hit_targets::mark(format!("tree-row-{id}")))
                            .children(crate::hit_targets::mark(format!("tree-{}", row.name)))
                            // One click on the arrow toggles (SPEC-0275 behaviour 8).
                            .child(
                                arrow
                                    .relative()
                                    .children(crate::hit_targets::mark(format!(
                                        "tree-arrow-{}",
                                        row.name
                                    )))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        let rows = this.tree.nav_rows();
                                        for c in crate::tree_nav::on_click(&rows, i, true, 1) {
                                            this.tree.apply(c);
                                        }
                                        window.focus(&this.tree_focus, cx);
                                        cx.notify();
                                    })),
                            )
                            // The icon is named by its key in the semantic tree, so a driver
                            // tells a package, a module file and a folder apart (SPEC-0275 v24
                            // behaviour 30).
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .relative()
                                    .child(crate::file_type_icons::with_override_mark(
                                        icon(kind),
                                        overridden,
                                    ))
                                    .semantics(
                                        crate::semantics::Semantics::new(
                                            crate::semantics::Role::Image,
                                        )
                                        .name(kind)
                                        .test_id(format!("tree-icon-{}", row.name)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .when(struck, super::struck_row::struck)
                                    // The project folder's name in bold (OBS-0020), and those of
                                    // module folders (SPEC-0048 v3 behaviour 10).
                                    .when(row.id == 0 || module, |d| {
                                        d.font_weight(gpui::FontWeight::BOLD)
                                    })
                                    .when_some(name_color, |d, color| d.text_color(color))
                                    .when(problem_rows[i], |d| problem_mark(d, error_color))
                                    .child(match &module_name {
                                        Some(m) => format!("{} [{m}]", row.name),
                                        None => row.name.clone(),
                                    }),
                            )
                            .when(struck, |d| this.struck_row_end(d, id, &row.name, cx))
                            // Only the project folder shows its path (SPEC-0061 v4 behaviour 16),
                            // in the muted colour, readable on the selection (OBS-0020).
                            .when(row.id == 0, |d| {
                                d.child(
                                    div()
                                        .ml_1()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_color(c(p.ui_muted))
                                        .child(root_path.clone()),
                                )
                            })
                            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                                window.focus(&this.tree_focus, cx);
                                // ⇧-click and ⌘-click select several rows (SPEC-0275 v3
                                // behaviour 24).
                                let m = e.modifiers();
                                let platform = if cfg!(target_os = "macos") {
                                    m.platform
                                } else {
                                    m.control
                                };
                                let mode = crate::tree_nav::click_mode(m.shift, platform);
                                if mode != crate::tree_nav::ClickMode::Replace {
                                    let selection = this.tree.row_selection().click(i, mode);
                                    this.tree.set_row_selection(&selection);
                                    cx.notify();
                                    return;
                                }
                                let rows = this.tree.nav_rows();
                                let clicks = e.click_count().min(2);
                                for c in crate::tree_nav::on_click(&rows, i, false, clicks) {
                                    if let Some(path) = this.tree.apply(c) {
                                        this.open_tree_path(&path, window, cx);
                                    }
                                }
                                if clicks == 1 {
                                    this.preview_from_tree(window, cx);
                                }
                                cx.notify();
                            }))
                            .map(|d| {
                                crate::mouse::on_row_menu(
                                    d,
                                    id == this.tree.selected,
                                    &this.tree_focus,
                                    cx.listener(
                                        move |this, e: &gpui::MouseDownEvent, window, cx| {
                                            this.tree_secondary(id, e, window, cx)
                                        },
                                    ),
                                )
                            })
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.tree_scroll)
        // The theme's tree border: 12 px left and right of the rows, 4 above the first row
        // (OBS-0020); the list adds its top padding twice, so half of it is given.
        .px(px(p.metrics.tree_margin[0]))
        .pt(px(2.))
        .flex_1();
        crate::mouse::on_secondary_click(
            div().id("project-panel"),
            cx.listener(|this, e: &gpui::MouseDownEvent, window, cx| {
                this.tree_secondary(0, e, window, cx)
            }),
        )
        .size_full()
        .flex()
        .flex_col()
        .track_focus(&self.tree_focus)
        .group(tool_window_group(ToolWindow::Project))
        // Header with the view chooser, the tree's buttons, Options and Hide (SPEC-0061 v4
        // behaviours 9 and 11, v6 behaviour 26).
        .child(self.tool_window_header(
            ToolWindow::Project,
            self.project_view_title(cx),
            Vec::new(),
            self.project_header_buttons(cx),
            self.tree_focus.contains_focused(window, cx),
            cx,
        ))
        .child(list)
    }

    /// Main toolbar: project widget and branch widget (SPEC-0061 behaviour 2).
    pub(super) fn toolbar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = Palette::current();
        let name = self
            .root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        // Room for the macOS window buttons; a window with its own menu has none there.
        let system_buttons = cfg!(target_os = "macos") && self.window_menu.is_none();
        let lead = if system_buttons { 83.0 } else { 8.0 };
        // Widget padding, corners and widest size of the theme (SPEC-0061 v4 behaviour 14).
        let widget = |id: &'static str| toolbar_widget(id);
        // The project's colour tints the toolbar from the left, fading out (SPEC-0061 v6
        // behaviour 28, OBS-0020: about a quarter of the avatar's colour, gone after 700 px).
        let tint = {
            let mut t: Hsla = c(p.accent);
            t.a = PROJECT_TINT_ALPHA;
            t
        };
        let mut clear = tint;
        clear.a = 0.;
        // The Islands themes take the project colour from the theme instead, dark and muted
        // (SPEC-0061 v14 behaviour 28a, OBS-0047 T1).
        let project_tint: gpui::AnyElement =
            match p.project_gradient {
                Some(g) => {
                    let window: Hsla = c(p.window);
                    let colour: Hsla = rgb(g.colour_for(&self.root.to_string_lossy())).into();
                    let mut gone = window;
                    gone.a = 0.;
                    // Highest at the middle of the project avatar.
                    let menu = self.window_menu.as_ref().map_or(0., |_| {
                        p.metrics.toolbar.button + crate::window_menu::BUTTON_GAP
                    });
                    let centre = lead + menu + 10.0;
                    let ramp = |from: Hsla, to: Hsla| {
                        gpui::linear_gradient(
                            90.,
                            gpui::linear_color_stop(from, 0.),
                            gpui::linear_color_stop(to, 1.),
                        )
                    };
                    // Towards the window colour downwards: as much as the toolbar's height is of
                    // the gradient's.
                    let mut fade = window;
                    fade.a = (toolbar_height() / g.height).clamp(0., 1.);
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .h_full()
                                .w(px(centre))
                                .bg(ramp(window, colour)),
                        )
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left(px(centre))
                                .h_full()
                                .w(px(g.width))
                                .bg(ramp(colour, window)),
                        )
                        .child(div().absolute().top_0().left_0().size_full().bg(
                            gpui::linear_gradient(
                                180.,
                                gpui::linear_color_stop(gone, 0.),
                                gpui::linear_color_stop(fade, 1.),
                            ),
                        ))
                        .into_any_element()
                }
                None => div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .h_full()
                    .w(px(PROJECT_TINT_WIDTH))
                    .bg(gpui::linear_gradient(
                        90.,
                        gpui::linear_color_stop(tint, 0.25),
                        gpui::linear_color_stop(clear, 1.),
                    ))
                    .into_any_element(),
            };
        let words = self.header_words(window, cx);
        let save = words
            .save_button
            .then(|| self.save_button(words.save.clone(), cx));
        let bar = div()
            .h(px(toolbar_height()))
            .flex_none()
            .relative()
            .flex()
            .items_center()
            .gap_2()
            .pl(px(lead))
            .child(project_tint)
            // Under the controls: a double click on none of them (SPEC-0061 v30 behaviour 61).
            .children(crate::title_bar::empty())
            .children(self.window_menu.clone())
            .child(self.overview_button(words.overview.clone(), cx))
            .child(
                widget("project-widget")
                    .tip(declared!(MAIN_TOOLBAR, "project-widget"))
                    .on_menu_click(
                        self.popup_open(Popup::Projects),
                        cx.listener(|this, _, window, cx| this.open_projects(window, cx)),
                    )
                    .child(
                        div()
                            .size(px(20.))
                            .rounded(px(4.))
                            .bg(c(p.accent))
                            .text_color(c(p.accent_text))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(chrome::project_initials(&name)),
                    )
                    .child(toolbar_label(name))
                    .child(widget_chevron()),
            )
            .when_some(self.branch_widget(), |d, (branch, warn)| {
                d.child(
                    widget("branch-widget")
                        .tip(declared!(MAIN_TOOLBAR, "branch-widget"))
                        .child(icon(if warn {
                            "status/warning"
                        } else {
                            "general/vcs"
                        }))
                        .child(toolbar_label(branch))
                        .child(widget_chevron())
                        .on_menu_click(
                            self.popup_open(Popup::Branches),
                            cx.listener(|this, _, window, cx| this.open_branches(window, cx)),
                        ),
                )
            })
            .children(save)
            // The free part moves the window where no title bar does (SPEC-0061 v21).
            .child(crate::window_buttons::drag_area(div().flex_1(), window, cx))
            // Code, Split or Preview, the first of the right group (SPEC-0394 behaviour 28).
            .children(self.show_as_button(words.view, window, cx))
            // The other people in the project room, before the run widget (`SPEC-0323` v5
            // behaviour 31).
            .children(self.share_button(cx))
            .children(self.room_avatars(cx))
            .child(self.run_widget(words, window, cx));
        self.bar_area(Area::Header, bar, window, cx)
    }

    /// Save after the branch, while names are on (SPEC-0061 v28 behaviour 76).
    fn save_button(
        &self,
        word: Option<String>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = Palette::current();
        let m = &p.metrics.toolbar;
        let button = div()
            .id("save-button")
            .map(crate::welcome_view::stop)
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .size(px(m.button))
            .rounded(px(m.radius))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .children(crate::title_bar::control())
            .tip(declared!(MAIN_TOOLBAR, "save-button"))
            .child(crate::icon_images::icon_sized(
                "ferris-idea/save@20x20",
                m.icon,
            ));
        with_word(button, word, true)
            .semantics(header_button_says(
                "save-button",
                ferris_idea_i18n::t!("names-save"),
                "SaveAll",
                true,
            ))
            .on_click(cx.listener(|this, _, window, cx| this.menu_action("SaveAll", window, cx)))
    }

    /// The run widget at the right of the toolbar (SPEC-0087 behaviour 1), with the words that fit
    /// (SPEC-0061 v28 behaviour 76).
    pub(super) fn run_widget(
        &self,
        words: HeaderWords,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // What the buttons start: the chosen configuration, else the current file.
        let [run, debug] = if self.run_selected.is_none() {
            ["RunClass", "DebugClass"]
        } else {
            ["Run", "Debug"] // not-shown: element id, counted by the names table
        };
        let p = Palette::current();
        let running = self.run_view.as_ref().is_some_and(|v| v.read(cx).running());
        let label = self
            .run_selected
            .clone()
            // Without a chosen configuration the widget names the current file, which Run and
            // Debug then start (SPEC-0061 v6 behaviour 28, OBS-0020).
            .unwrap_or_else(|| ferris_idea_i18n::t!("run-list-current-file"));
        let config = self.run_selected.clone();
        let debug_config = self.run_selected.clone();
        // Grey and without effect while "Current File" offers nothing to run (SPEC-0061 v17
        // behaviour 66).
        let runnable = self.run_buttons_enabled(cx);
        // In safe mode they say so and refuse, whatever there is to run (SPEC-0278 behaviour 5e).
        let held = self.in_safe_mode().then_some(Held::Start);
        let can_run = runnable || held.is_some();
        let by_key = window.last_input_was_keyboard();
        let hints = [0, 1].map(|i| {
            let focused = self.start_focus_of[i].is_focused(window);
            held.filter(|_| focused && by_key).map(held_back::hint)
        });
        let [run_hint, debug_hint] = hints;
        // Square buttons of `MainToolbar.Button.size` with 20 px icons (SPEC-0061 v4 behaviour 14).
        let m = p.metrics.toolbar.clone();
        let button = move |id: &'static str| {
            div()
                .id(id)
                .map(crate::welcome_view::stop)
                .flex()
                .items_center()
                .justify_center()
                .size(px(m.button))
                .rounded(px(m.radius))
                .hover(|s| s.bg(c(p.toolbar_hover)))
                // Two quick clicks press it twice and never zoom the window (SPEC-0061 v15
                // behaviour 61).
                .children(crate::title_bar::control())
        };
        let run_button = move |id: &'static str| {
            if can_run {
                button(id)
            } else {
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(m.button))
                    .rounded(px(m.radius))
            }
        };
        let toolbar_icon = |key: &str| crate::icon_images::icon_sized(key, m.icon);
        let run_icon = |key: &str| {
            if can_run {
                held_back::marked(crate::icon_images::icon_sized(key, m.icon), held)
            } else {
                crate::icon_images::icon_sized_disabled(key, m.icon)
            }
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .pr_2()
            .child(
                toolbar_widget("run-widget")
                    .tip(declared!(MAIN_TOOLBAR, "run-widget"))
                    .child(toolbar_label(label))
                    .child(widget_chevron())
                    .on_menu_click(
                        self.popup_open(Popup::RunChooser),
                        cx.listener(|this, _, window, cx| {
                            this.open_run_chooser_as(true, window, cx)
                        }),
                    ),
            )
            .child(
                with_word(
                    run_button("run-button").child(run_icon("run/run")),
                    words.run,
                    can_run,
                )
                // Names the configuration it runs (`SPEC-0294` behaviour 2).
                .tip_with("run-button", move || {
                    let mut tip = crate::tips::of(declared!(MAIN_TOOLBAR, "run-button"));
                    if let Some(name) = &config {
                        tip.title = ferris_idea_i18n::t!("tip-start-run", name = name.as_str());
                    } else if !runnable {
                        tip.title = ferris_idea_i18n::t!("tip-start-nothing");
                    }
                    held_back::tip(tip, held)
                })
                .relative()
                .semantics(held_back::described(
                    header_button_says(
                        "run-button",
                        ferris_idea_i18n::t!("names-run"),
                        run,
                        can_run,
                    ),
                    held,
                ))
                .when(can_run, |d| d.track_focus(&self.start_focus_of[0]))
                .children(run_hint)
                .on_click(cx.listener(|this, _, window, cx| {
                    if !this.run_buttons_enabled(cx) {
                        if this.refuses(cx) {
                            this.refuse_held(Held::Start, cx);
                        }
                        return;
                    }
                    if this.run_selected.is_none() {
                        this.menu_action("RunClass", window, cx)
                    } else {
                        this.run_selected(window, cx)
                    }
                })),
            )
            .child(
                with_word(
                    run_button("debug-button").child(run_icon("run/debug")),
                    words.debug,
                    can_run,
                )
                .tip_with("debug-button", move || {
                    let mut tip = crate::tips::of(declared!(MAIN_TOOLBAR, "debug-button"));
                    if let Some(name) = &debug_config {
                        tip.title = ferris_idea_i18n::t!("tip-start-debug", name = name.as_str());
                    } else if !runnable {
                        tip.title = ferris_idea_i18n::t!("tip-start-nothing");
                    }
                    held_back::tip(tip, held)
                })
                .relative()
                .semantics(held_back::described(
                    header_button_says(
                        "debug-button",
                        ferris_idea_i18n::t!("names-debug"),
                        debug,
                        can_run,
                    ),
                    held,
                ))
                .when(can_run, |d| d.track_focus(&self.start_focus_of[1]))
                .children(debug_hint)
                .on_click(cx.listener(|this, _, window, cx| {
                    if !this.run_buttons_enabled(cx) {
                        if this.refuses(cx) {
                            this.refuse_held(Held::Start, cx);
                        }
                        return;
                    }
                    if this.run_selected.is_none() {
                        this.menu_action("DebugClass", window, cx)
                    } else {
                        this.debug_selected(window, cx)
                    }
                })),
            )
            .when(running, |d| {
                d.child(
                    with_word(
                        button("stop-button").child(toolbar_icon("run/stop")),
                        words.stop,
                        true,
                    )
                    .tip(declared!(MAIN_TOOLBAR, "stop-button"))
                    .relative()
                    .semantics(header_button_says(
                        "stop-button",
                        ferris_idea_i18n::t!("names-stop"),
                        "Stop", // not-shown: element id, counted by the names table
                        true,
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.stop_run(cx))),
                )
            })
            .child(self.run_more_button(cx))
            .child(
                button("search-everywhere-button")
                    .tip(declared!(MAIN_TOOLBAR, "search-everywhere-button"))
                    .child(toolbar_icon("general/search@20x20"))
                    // Opens the Search Everywhere popup as ⇧⇧ does: no effect outside the window
                    // (SPEC-0319 v10 behaviour 56c).
                    .relative()
                    .semantics(
                        crate::semantics::Semantics::new(crate::semantics::Role::Button)
                            .name(t!("e4-search-everywhere"))
                            .test_id("search-everywhere-button")
                            .action(crate::semantics::AxAction::Click)
                            .effects(&[crate::semantics::Effect::None]),
                    )
                    .on_menu_click(
                        self.popup_open(Popup::Everywhere),
                        cx.listener(|this, _, window, cx| {
                            this.menu_action("SearchEverywhere", window, cx)
                        }),
                    ),
            )
            .child(self.settings_button(cx))
    }

    /// The entries of a main toolbar menu as menu items; a click closes the menu with `close` and
    /// runs the entry's action (SPEC-0061 v5 behaviour 19, v6 behaviour 28).
    pub(super) fn toolbar_menu_items(
        &self,
        place: &'static str,
        entries: &'static [ferris_idea_ui::menus::Entry],
        close: fn(&mut Self),
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let p = Palette::current();
        entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match *e {
                ferris_idea_ui::menus::Entry::Action(label, action) => Some(
                    crate::metrics::menu_item((place, i), false)
                        .child(crate::menu_texts::entry(action, label))
                        // The shortcut after the label (OBS-0020).
                        .child(div().ml_auto().pl_6().text_color(c(p.ui_muted)).child(
                            crate::context_menu::shortcut_label(
                                action,
                                &crate::keymaps::current(),
                                crate::tips::macos(),
                            ),
                        ))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            close(this);
                            this.menu_action(action, window, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                // A line inset like the items, in the popup's border colour (OBS-0020).
                ferris_idea_ui::menus::Entry::Separator => Some(
                    div()
                        .my_1()
                        .mx(px(8.))
                        .h(px(1.))
                        .bg(c(p.popup_border))
                        .into_any_element(),
                ),
                ferris_idea_ui::menus::Entry::Sub(..) => None,
            })
            .collect()
    }

    /// Settings (the gear) at the right end of the toolbar: a menu with Settings, Plugins, Theme
    /// and Keymap, as the reference's button opens a menu (SPEC-0061 v6 behaviour 28, OBS-0020).
    pub(super) fn settings_button(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let m = p.metrics.toolbar.clone();
        let close = |this: &mut Self| this.settings_menu = false;
        let menu = self.settings_menu.then(|| {
            let items = self.toolbar_menu_items(
                "settings-menu-item",
                ferris_idea_ui::menus::SETTINGS_BUTTON_MENU,
                close,
                cx,
            );
            crate::metrics::under_button(
                true,
                crate::metrics::menu_frame()
                    .occlude()
                    .semantics(
                        Semantics::new(Role::Menu)
                            .name(t!("e4-settings-menu"))
                            .test_id("settings-menu"),
                    )
                    .min_w(px(200.))
                    .bg(c(p.popup))
                    .flex()
                    .flex_col()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.settings_menu = false;
                        cx.notify();
                    }))
                    .children(items),
            )
        });
        div()
            .relative()
            .child(
                div()
                    .id("settings-button")
                    .map(crate::welcome_view::stop)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(m.button))
                    .rounded(px(m.radius))
                    .hover(|s| s.bg(c(p.toolbar_hover)))
                    .when(self.settings_menu, |d| d.bg(c(p.toolbar_hover)))
                    .children(crate::title_bar::control())
                    // No tooltip over the open menu (OBS-0020).
                    .when(!self.settings_menu, |d| {
                        d.tip(declared!(MAIN_TOOLBAR, "settings-button"))
                    })
                    .child(crate::icon_images::icon_sized(
                        "general/settings@20x20",
                        m.icon,
                    ))
                    .on_menu_click(
                        self.settings_menu,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.run_more_menu = false;
                            this.settings_menu = !this.settings_menu;
                            cx.notify();
                        }),
                    ),
            )
            .children(menu)
            .into_any_element()
    }

    /// More actions (⋮) after the run widget, with its menu (SPEC-0061 v5 behaviour 19): the
    /// entries of `menus::RUN_WIDGET_MORE`.
    pub(super) fn run_more_button(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let m = p.metrics.toolbar.clone();
        let menu = self.run_more_menu.then(|| {
            let items = self.toolbar_menu_items(
                "run-more-item",
                ferris_idea_ui::menus::RUN_WIDGET_MORE,
                |this| this.run_more_menu = false,
                cx,
            );
            crate::metrics::under_button(
                true,
                crate::metrics::menu_frame()
                    .occlude()
                    .semantics(
                        Semantics::new(Role::Menu)
                            .name(t!("e4-more-actions"))
                            .test_id("run-more-menu"),
                    )
                    .min_w(px(200.))
                    .bg(c(p.popup))
                    .flex()
                    .flex_col()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.run_more_menu = false;
                        cx.notify();
                    }))
                    .children(items),
            )
        });
        div()
            .relative()
            .child(
                div()
                    .id("run-more")
                    .map(crate::welcome_view::stop)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(m.button))
                    .rounded(px(m.radius))
                    .hover(|s| s.bg(c(p.toolbar_hover)))
                    .when(self.run_more_menu, |d| d.bg(c(p.toolbar_hover)))
                    .children(crate::title_bar::control())
                    .when(!self.run_more_menu, |d| {
                        d.tip(declared!(MAIN_TOOLBAR, "run-more"))
                    })
                    .child(crate::icon_images::icon_sized(
                        "general/moreVertical",
                        m.icon,
                    ))
                    .on_menu_click(
                        self.run_more_menu,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.settings_menu = false;
                            this.run_more_menu = !this.run_more_menu;
                            cx.notify();
                        }),
                    ),
            )
            .children(menu)
            .into_any_element()
    }

    /// Stripe at the right edge with the buttons of the right-docked tool windows (SPEC-0167
    /// behaviour 2).
    pub(super) fn right_stripe(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.stripe_on(Side::Right, window, cx)
    }

    /// Stripe at the left edge: left-docked tool windows at the top, bottom-docked ones at the foot
    /// (SPEC-0061 behaviour 3, SPEC-0167 behaviour 2).
    pub(super) fn stripe(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.stripe_on(Side::Left, window, cx)
    }

    /// The left or right stripe: buttons of the theme's size without gaps, as wide as a button;
    /// the side's first half, a line and its second half at the top (the left stripe ends them
    /// with the More tool windows button), the bottom part's windows at the foot, stacked from
    /// the foot upward (SPEC-0061 v4 behaviours 12 and 13, v7 behaviours 38 and 41).
    pub(super) fn stripe_on(
        &self,
        stripe: Side,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let p = Palette::current();
        // What fits the height, with names or without (SPEC-0061 v28 behaviour 75).
        let fits = self.side_bar(stripe, window, cx);
        let mut buttons = |group: Vec<(ToolWindow, Option<Label>)>| {
            group
                .into_iter()
                .map(|(w, label)| {
                    let focused = self.tool_window_focused(w, window, cx);
                    self.stripe_button(w, stripe, focused, label, cx)
                })
                .collect::<Vec<_>>()
        };
        let top = buttons(fits.top);
        let split = buttons(fits.split);
        let foot = buttons(fits.foot);
        // A line between the two halves (SPEC-0061 v7 behaviour 38).
        let line = (!split.is_empty()).then(|| {
            div()
                .flex_none()
                .w_full()
                .h(px(HALVES_LINE))
                .flex()
                .items_center()
                .justify_center()
                .child(div().w(px(16.)).h(px(1.)).bg(c(p.popup_border)))
        });
        let area = match stripe {
            Side::Right => Area::RightBar,
            _ => Area::LeftBar,
        };
        let bar = div()
            .w(px(stripe_width(cx)))
            .flex_none()
            .relative()
            .child(self.measure("stripe"))
            .flex()
            .flex_col()
            .children(top)
            .children(line)
            .children(split)
            .when(fits.more, |d| d.child(self.more_button(stripe, window, cx)))
            .child(div().flex_1())
            .children(foot);
        self.bar_area(area, bar, window, cx)
    }

    /// The More tool windows button ("…") with its popup: every existing tool window by title
    /// with its icon and shortcut, the shown ones ticked, removed ones marked (SPEC-0061 v7
    /// behaviour 41). The right stripe has it only while not all its buttons fit (v28 behaviour 75).
    pub(super) fn more_button(
        &self,
        stripe: Side,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let s = &p.metrics.stripe;
        let left = stripe != Side::Right;
        let label = Self::more_label(window, cx);
        let [width, height, hx, hy, hw, hh] = button_frame(s, left, label.as_ref());
        let open = self.more_menu.filter(|(at, _)| *at == stripe);
        let (id, tip) = if left {
            ("stripe-more", "tool-window-more")
        } else {
            ("stripe-more-right", "tool-window-more-right")
        };
        let highest = f32::from(window.viewport_size().height) - 16.;
        let menu = open.map(|(_, at)| {
            let keymap = crate::keymaps::current();
            let items: Vec<gpui::AnyElement> = self
                .more_tool_windows_listed()
                .into_iter()
                .enumerate()
                .map(|(i, w)| {
                    let shown = self.tool_window_shown(w);
                    let removed = self.tool_layout.removed(w);
                    crate::metrics::menu_item(
                        gpui::SharedString::from(format!("more-tool-window-{}", w.id())),
                        at == Some(i),
                    )
                    .relative()
                    .semantics(
                        crate::semantics::Semantics::new(crate::semantics::Role::MenuItem)
                            .name(window_name(w))
                            .test_id(format!("more-tool-window-{}", w.id()))
                            .checked(shown)
                            .selected(at == Some(i))
                            .action(crate::semantics::AxAction::Click)
                            .effects(&ferris_idea_uidriver::command::tool_window_effects(w.id())),
                    )
                    .flex()
                    .items_center()
                    // Fixed columns: tick, icon, title, then the note with a gap (each in a box
                    // of its own, so the title never runs into the icon or the note).
                    .child(
                        div()
                            .w(px(16.))
                            .flex_none()
                            .child(if shown { "✓" } else { "" }),
                    )
                    .child(
                        div()
                            .w(px(16.))
                            .mr(px(8.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .child(crate::icon_images::icon(w.icon())),
                    )
                    .child(div().flex_none().child(window_name(w)))
                    .when(removed, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .ml(px(8.))
                                .text_color(c(p.ui_dim))
                                .child(ferris_idea_i18n::t!("frame-not-in-sidebar")),
                        )
                    })
                    .child(div().ml_auto().pl_4().text_color(c(p.ui_muted)).child(
                        crate::context_menu::shortcut_label(
                            w.action(),
                            &keymap,
                            crate::tips::macos(),
                        ),
                    ))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.choose_more_tool_window(w, window, cx);
                    }))
                    .into_any_element()
                })
                .collect();
            gpui::deferred(
                gpui::anchored()
                    .anchor(if left {
                        gpui::Anchor::TopLeft
                    } else {
                        gpui::Anchor::TopRight
                    })
                    .offset(gpui::point(px(if left { width - 4. } else { -4. }), px(0.)))
                    .snap_to_window()
                    .child(
                        crate::metrics::menu_frame()
                            .id("more-tool-windows")
                            .occlude()
                            .min_w(px(240.))
                            // A low window scrolls the list.
                            .max_h(px(highest))
                            .overflow_y_scroll()
                            .track_scroll(&self.more_scroll)
                            .bg(c(p.popup))
                            .flex()
                            .flex_col()
                            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                this.more_menu = None;
                                cx.notify();
                            }))
                            .children(items),
                    ),
            )
        });
        div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .child(
                div()
                    .id(id)
                    .map(crate::welcome_view::stop)
                    .absolute()
                    .left(px(hx))
                    .top(px(hy))
                    .w(px(hw))
                    .h(px(hh))
                    .rounded(px(s.radius))
                    .map(|d| button_column(d, label.is_some()))
                    .when(open.is_none(), |d| {
                        d.tip_with(tip, || {
                            crate::tips::of(declared!(TOOL_WINDOW_HEADER, "tool-window-more"))
                        })
                    })
                    .when(open.is_some(), |d| d.bg(c(p.stripe_shown)))
                    .hover(|st| st.bg(c(p.toolbar_hover)))
                    .child(crate::icon_images::icon_sized(
                        "ferris-idea/moreHorizontal",
                        s.icon,
                    ))
                    .children(label.map(|l| label_lines(&l, false, open.is_some())))
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(ferris_idea_i18n::t!("names-more"))
                            .test_id(id)
                            .expanded(open.is_some())
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_menu_click(
                        open.is_some(),
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_more_at(stripe, cx);
                        }),
                    ),
            )
            .children(menu)
            .into_any_element()
    }

    /// A stripe button: highlighted while its window is shown, a click toggles it, a right click
    /// opens the menu with "Move to …" and "Hide" (SPEC-0167 behaviours 2 and 5).
    pub(super) fn stripe_button(
        &self,
        w: ToolWindow,
        stripe: Side,
        focused: bool,
        label: Option<Label>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let shown = self.tool_window_shown(w);
        // The accent only while the window has the focus, grey while it is shown without it
        // (SPEC-0061 v6 behaviour 27, OBS-0020).
        let active = shown && focused;
        let s = &p.metrics.stripe;
        // The highlight inside the button, towards the editor (SPEC-0061 v4 behaviour 12).
        let left = stripe != Side::Right;
        let [width, height, hx, hy, hw, hh] = button_frame(s, left, label.as_ref());
        let menu = (self.stripe_menu == Some(w)).then(|| {
            let (corner, dx) = match stripe {
                Side::Right => (gpui::Anchor::TopRight, -4.),
                _ => (gpui::Anchor::TopLeft, width - 4.),
            };
            self.tool_window_menu(w, "stripe", corner, gpui::point(px(dx), px(0.)), cx)
        });
        // A number of sessions that need the person, also in the tooltip (SPEC-0363
        // behaviour 16).
        let badge = self.stripe_badge(w, cx);
        let says = badge.as_ref().map(|b| b.says.clone());
        div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .child(
                div()
                    .id(gpui::SharedString::from(format!("stripe-{}", w.id())))
                    .map(crate::welcome_view::stop)
                    .absolute()
                    .left(px(hx))
                    .top(px(hy))
                    // Title and activation shortcut (`SPEC-0294` behaviour 3).
                    .tip_with(format!("stripe-{}", w.id()), move || {
                        let mut tip = ferris_idea_ui::tooltip::stripe(
                            w,
                            &crate::keymaps::current(),
                            crate::tips::macos(),
                        );
                        tip.title = window_name(w);
                        if let Some(says) = &says {
                            tip.title = says.clone();
                        }
                        tip
                    })
                    .w(px(hw))
                    .h(px(hh))
                    .rounded(px(s.radius))
                    .map(|d| button_column(d, label.is_some()))
                    .when(active, |d| d.bg(c(p.stripe_selected)))
                    .when(shown && !active, |d| d.bg(c(p.stripe_shown)))
                    .when(!shown, |d| d.hover(|s| s.bg(c(p.toolbar_hover))))
                    // On the selected background in the colour of the name (v29); 20 px icons.
                    .child(if active {
                        let rgb = crate::button_names::name_rgb(p, true, true);
                        crate::icon_images::icon_in_colour(w.stripe_icon(), rgb, s.icon)
                    } else {
                        crate::icon_images::icon_sized(w.stripe_icon(), s.icon)
                    })
                    .children(label.map(|l| label_lines(&l, active, shown)))
                    // Said once: the lines under the icon are this name and this key. A switch, on while
                    // the window is shown: "Commit" as a button is the one inside that window.
                    .semantics(
                        Semantics::new(Role::Switch)
                            .name(window_name(w))
                            .test_id(format!("stripe-{}", w.id()))
                            .keyboard_shortcut(crate::keymaps::label(w.action()))
                            .checked(shown)
                            .action(AxAction::Click)
                            .effects(&ferris_idea_uidriver::command::tool_window_effects(w.id())),
                    )
                    .on_click(cx.listener(move |this, e: &gpui::ClickEvent, window, cx| {
                        // ⌥-click: in the other half of the side (SPEC-0061 v10 behaviour 50).
                        if e.modifiers().alt {
                            this.alt_click_tool_window(w, window, cx);
                        } else if this.tool_window_shown(w) {
                            this.hide_tool_window(w);
                            this.focus_active(window, cx);
                            cx.notify();
                        } else {
                            this.toggle_tool_window(w, window, cx);
                        }
                    }))
                    .map(|d| {
                        crate::mouse::on_secondary_click(
                            d,
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.stripe_menu = Some(w);
                                cx.notify();
                            }),
                        )
                    }),
            )
            .children(badge.map(|b| Self::stripe_badge_element(&b, w)))
            .children(menu)
            .into_any_element()
    }
}
