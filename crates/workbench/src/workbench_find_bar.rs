//! The find and replace bar of the editor in the workbench. Moved out of `workbench_view.rs` without
//! a change (ROADMAP M8.8).

use super::*;

impl WorkbenchView {
    /// The Find in Files panel, if it was opened.
    pub fn find_in_files(&self) -> Option<Entity<FindInFilesView>> {
        self.find_in_files.clone()
    }

    /// Closes the find bar, removes the highlights and returns to the editor (behaviour 6).
    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.remember_find_query(cx);
        if self.find.take().is_some() {
            for editor in self.editors.values() {
                editor.update(cx, |e, cx| e.set_highlights(Vec::new(), cx));
            }
        }
        self.focus_active(window, cx);
        cx.notify();
    }

    /// Searches the active editor again when the query, the options, the tab or the text changed.
    /// `select` moves the editor's selection to the current match (typing in the query, options);
    /// edits of the text only refresh the highlights (behaviour 2).
    pub(super) fn refind(&mut self, select: bool, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let Some(path) = self.active_path() else {
            return;
        };
        let Some(bar) = self.find.as_mut() else {
            return;
        };
        if bar.watch.as_ref().is_none_or(|(p, _)| *p != path) {
            let watch = cx.observe(&editor, |this, _, cx| this.refind(false, cx));
            bar.watch = Some((path.clone(), watch));
        }
        let query = bar.query_of(cx);
        let revision = editor.read(cx).revision();
        let target = Some((path.clone(), revision));
        let query_changed = bar.searched.as_ref() != Some(&query);
        if !query_changed && bar.target == target {
            return;
        }
        let (text, caret) = {
            let e = editor.read(cx);
            (e.state.buffer.text(), e.caret())
        };
        // A new query starts at the caret; an edit of the text keeps the current match's place.
        let from = match (query_changed, bar.state.current_range()) {
            (false, Some(r)) => r.start,
            (true, _) => editor.read(cx).state.carets.primary().range().start,
            _ => caret,
        };
        bar.state = narrowed(bar, &query, &text, from, &path);
        bar.searched = Some(query);
        bar.target = target;
        let ranges = bar.state.matches.clone();
        let current = bar
            .state
            .current_range()
            .filter(|_| select && query_changed && bar.scroll_while_typing);
        editor.update(cx, |e, cx| {
            e.set_highlights(ranges, cx);
            if let Some(r) = current {
                e.select_range(r, cx);
            }
        });
        cx.notify();
    }

    /// Next or previous match, selected in the editor (behaviour 3).
    pub(super) fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.refind(false, cx);
        let Some(editor) = self.active_editor() else {
            return;
        };
        let Some(bar) = self.find.as_mut() else {
            return;
        };
        bar.state.step(forward);
        if let Some(r) = bar.state.current_range() {
            editor.update(cx, |e, cx| e.select_range(r, cx));
        }
        cx.notify();
    }

    /// The text of the find bar's search field, `None` while the bar is closed.
    pub fn find_query_text(&self, cx: &gpui::App) -> Option<String> {
        let bar = self.find.as_ref()?;
        Some(bar.query.read(cx).state.buffer.text())
    }

    /// Counter text of the find bar, `None` while it is closed (`SPEC-0065` behaviour 4).
    pub fn find_label(&self, cx: &gpui::App) -> Option<String> {
        let bar = self.find.as_ref()?;
        Some(bar.state.label(&bar.query.read(cx).state.buffer.text()))
    }

    pub(super) fn find_bar(&self, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let bar = self.find.as_ref()?;
        let p = Palette::current();
        let label = bar.state.label(&bar.query.read(cx).state.buffer.text());
        let failed = bar.state.error.is_some()
            || (bar.state.matches.is_empty() && !bar.query.read(cx).state.buffer.is_empty());
        let nav = |control: &'static ferris_idea_ui::tooltip::Control,
                   text: &'static str,
                   forward: bool,
                   cx: &mut Context<Self>| {
            div()
                .id(control.name)
                .tip(control)
                .px_1()
                .rounded(px(4.))
                .hover(|s| s.bg(c(p.toolbar_hover)))
                .child(text)
                .on_click(cx.listener(move |this, _, _, cx| this.find_step(forward, cx)))
        };
        let tool =
            |control: &'static ferris_idea_ui::tooltip::Control, key: &'static str, on: bool| {
                div()
                    .id(control.name)
                    .tip(control)
                    .size(px(20.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .when(on, |d| d.bg(c(p.tab_selected)))
                    .hover(|s| s.bg(c(p.toolbar_hover)))
                    .child(icon(key))
            };
        let button = |id: &'static str, text: &'static str| {
            div()
                .id(id)
                .px_2()
                .h(px(22.))
                .flex()
                .items_center()
                .rounded(px(4.))
                .border_1()
                .border_color(c(p.separator))
                .hover(|s| s.bg(c(p.toolbar_hover)))
                .child(text)
        };
        let query_lines = bar
            .query
            .read(cx)
            .state
            .buffer
            .text()
            .split('\n')
            .count()
            .clamp(1, 4) as f32;
        // Each field is a visible box with an icon or placeholder that says what goes in it
        // (SPEC-0065 v3 behaviour 9; hand test 2026-11-01); v4: history, clear and new line.
        let field_box = |history: bool,
                         placeholder: &'static str,
                         empty: bool,
                         lines: f32,
                         field: Entity<EditorView>,
                         clear: gpui::AnyElement,
                         newline: gpui::AnyElement| {
            div()
                .w(px(320.))
                .h(px(FIELD_HEIGHT * lines + 4.))
                .flex()
                .items_center()
                .gap_1()
                .px_1()
                .rounded(px(5.))
                .border_1()
                .border_color(c(p.separator))
                .bg(rgb(p.background))
                .when(history, |d| {
                    d.child(
                        div()
                            .id("find-history")
                            .tip(declared!(FIND_BAR, "find-history"))
                            .flex()
                            .items_center()
                            .child(icon("general/search"))
                            .child(icon("general/chevronDown"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(b) = this.find.as_mut() {
                                    b.menu = (b.menu != Some(FindMenu::History))
                                        .then_some(FindMenu::History);
                                }
                                cx.notify();
                            })),
                    )
                })
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .h(px(FIELD_HEIGHT * lines))
                        .overflow_hidden()
                        .child(field)
                        .when(empty, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left(px(4.))
                                    .h(px(FIELD_HEIGHT))
                                    .flex()
                                    .items_center()
                                    .text_color(c(p.ui_dim))
                                    .child(placeholder),
                            )
                        }),
                )
                .when(!empty, |d| d.child(clear))
                .child(newline)
        };
        let query_empty = bar.query.read(cx).state.buffer.is_empty();
        let replace_empty = bar
            .replace
            .as_ref()
            .is_none_or(|f| f.read(cx).state.buffer.is_empty());
        // The replacement of the current match, shown next to the field instead of over the
        // code (v4 behaviour 18, IMP-0331).
        let replace_preview = bar.replace.as_ref().and_then(|field| {
            if !bar.regex {
                return None;
            }
            let editor = self.active_editor()?;
            let current = bar.state.current_range()?;
            let text = editor.read(cx).state.buffer.text();
            let replacement = field.read(cx).state.buffer.text();
            find_model::replacements_with(
                &bar.query_of(cx),
                &text,
                &replacement,
                bar.preserve_case,
                &[],
            )
            .into_iter()
            .find(|(r, _)| *r == current)
            .map(|(_, new)| new)
        });
        let replace_row = bar.replace.clone().map(|field| {
            let clear = div()
                .id("replace-clear")
                .size(px(16.))
                .child(icon("general/closeSmall"))
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(f) = this.find.as_ref().and_then(|b| b.replace.clone()) {
                        f.update(cx, |f, cx| f.set_text("", cx));
                    }
                }))
                .into_any_element();
            let newline = tool(
                declared!(FIND_BAR, "replace-preserve-case"),
                "ferris-idea/preserveCase",
                bar.preserve_case,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(b) = this.find.as_mut() {
                    b.preserve_case = !b.preserve_case;
                }
                cx.notify();
            }))
            .into_any_element();
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .pl(px(30.))
                .h(px(HEADER_HEIGHT))
                .child(field_box(
                    false,
                    "Replace with",
                    replace_empty,
                    1.,
                    field,
                    clear,
                    newline,
                ))
                .child(
                    button("replace-one", "Replace")
                        .on_click(cx.listener(|this, _, _, cx| this.replace_current(cx))),
                )
                .child(
                    button("replace-all", "Replace All")
                        .on_click(cx.listener(|this, _, _, cx| this.replace_all(cx))),
                )
                .child(
                    button("replace-exclude", "Exclude")
                        .tip(declared!(FIND_BAR, "replace-exclude"))
                        .on_click(cx.listener(|this, _, _, cx| this.exclude_current(cx))),
                )
                .children(replace_preview.map(|new| {
                    div()
                        .text_color(c(p.ui_muted))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(format!("→ {new}"))
                }))
        });
        let replacing = bar.replace.is_some();
        let narrowed = bar.in_selection.is_some()
            || bar.context != ferris_idea_languages::syntax::SearchContext::Anywhere;
        let clear = div()
            .id("find-clear")
            .tip(declared!(FIND_BAR, "find-clear"))
            .size(px(16.))
            .child(icon("general/closeSmall"))
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(q) = this.find.as_ref().map(|b| b.query.clone()) {
                    q.update(cx, |q, cx| q.set_text("", cx));
                }
            }))
            .into_any_element();
        let newline = tool(
            declared!(FIND_BAR, "find-newline"),
            "ferris-idea/newLine",
            false,
        )
        .on_click(cx.listener(|this, _, _, cx| this.find_new_line(cx)))
        .into_any_element();
        let row = div()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .min_h(px(HEADER_HEIGHT))
            .child(
                tool(
                    declared!(FIND_BAR, "find-replace-toggle"),
                    if replacing {
                        "general/chevronDown"
                    } else {
                        "general/chevronRight"
                    },
                    false,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    if this.find.as_ref().is_some_and(|b| b.replace.is_some()) {
                        if let Some(b) = this.find.as_mut() {
                            b.replace = None;
                        }
                        cx.notify();
                    } else {
                        this.open_replace(window, cx);
                    }
                })),
            )
            .child(field_box(
                true,
                "Search",
                query_empty,
                query_lines,
                bar.query.clone(),
                clear,
                newline,
            ))
            .child(toggle_button(
                crate::tips::declared!(FIND_BAR, "find-case"),
                "Cc",
                bar.match_case,
                cx,
                |this: &mut Self, cx| {
                    if let Some(b) = this.find.as_mut() {
                        b.match_case = !b.match_case;
                    }
                    this.refind(true, cx);
                },
            ))
            .child(toggle_button(
                crate::tips::declared!(FIND_BAR, "find-words"),
                "W",
                bar.whole_words,
                cx,
                |this: &mut Self, cx| {
                    if let Some(b) = this.find.as_mut() {
                        b.whole_words = !b.whole_words;
                    }
                    this.refind(true, cx);
                },
            ))
            .child(toggle_button(
                crate::tips::declared!(FIND_BAR, "find-regex"),
                ".*",
                bar.regex,
                cx,
                |this: &mut Self, cx| {
                    if let Some(b) = this.find.as_mut() {
                        b.regex = !b.regex;
                    }
                    this.refind(true, cx);
                },
            ))
            .child(
                div()
                    .min_w(px(70.))
                    .text_color(if failed {
                        c(p.error_text)
                    } else {
                        c(p.ui_muted)
                    })
                    .child(label),
            )
            .child(nav(declared!(FIND_BAR, "find-prev"), "↑", false, cx))
            .child(nav(declared!(FIND_BAR, "find-next"), "↓", true, cx))
            .child(
                tool(
                    declared!(FIND_BAR, "find-filter"),
                    "ferris-idea/filter",
                    narrowed,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(b) = this.find.as_mut() {
                        b.menu = (b.menu != Some(FindMenu::Filter)).then_some(FindMenu::Filter);
                    }
                    cx.notify();
                })),
            )
            .child(
                tool(
                    declared!(FIND_BAR, "find-more"),
                    "general/moreVertical",
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(b) = this.find.as_mut() {
                        b.menu = (b.menu != Some(FindMenu::More)).then_some(FindMenu::More);
                    }
                    cx.notify();
                })),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("find-close")
                    .tip(declared!(FIND_BAR, "find-close"))
                    .size(px(16.))
                    .child(icon("general/closeSmall"))
                    .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx))),
            );
        let menu = bar.menu.map(|m| self.find_menu(m, cx));
        Some(
            div()
                .id("find-bar")
                .relative()
                .flex()
                .flex_col()
                .flex_none()
                .py_1()
                .bg(c(p.island))
                .border_b_1()
                .border_color(c(p.separator))
                .capture_key_down(cx.listener(Self::on_find_key))
                .child(row)
                .children(replace_row)
                .children(menu),
        )
    }

    /// The open menu of the find bar: recent searches, the filter, or "more" (SPEC-0065 v4
    /// behaviours 10, 12–15).
    pub(super) fn find_menu(&self, menu: FindMenu, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let Some(bar) = self.find.as_ref() else {
            return div().into_any_element();
        };
        let entry = |id: String, mark: bool, text: String, shortcut: String| {
            div()
                .id(gpui::SharedString::from(id))
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .h(px(22.))
                .rounded(px(4.))
                .hover(|s| s.bg(c(p.tree_hover)))
                .child(div().w(px(12.)).child(if mark { "✓" } else { "" }))
                .child(div().flex_1().child(text))
                .child(div().text_color(c(p.ui_muted)).child(shortcut))
        };
        let shortcut = |id: &str| {
            crate::keymaps::current()
                .shortcuts(id)
                .first()
                .map(|s| s.display(cfg!(target_os = "macos")))
                .unwrap_or_default()
        };
        let items: Vec<gpui::AnyElement> = match menu {
            FindMenu::History => {
                if self.find_history.is_empty() {
                    vec![
                        div()
                            .px_2()
                            .text_color(c(p.ui_muted))
                            .child("No recent searches")
                            .into_any_element(),
                    ]
                } else {
                    self.find_history
                        .iter()
                        .enumerate()
                        .map(|(i, q)| {
                            let q = q.clone();
                            entry(
                                format!("find-history-{i}"),
                                false,
                                q.replace('\n', "⏎"),
                                String::new(),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(b) = this.find.as_mut() {
                                    b.menu = None;
                                    let field = b.query.clone();
                                    let q = q.clone();
                                    field.update(cx, |f, cx| f.set_text(&q, cx));
                                }
                                cx.notify();
                            }))
                            .into_any_element()
                        })
                        .collect()
                }
            }
            FindMenu::Filter => {
                let mut items = vec![
                    entry(
                        "find-in-selection".into(),
                        bar.in_selection.is_some(),
                        "Search in Selection".into(),
                        shortcut("ToggleInSelection"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_in_selection(cx)))
                    .into_any_element(),
                    div()
                        .px_2()
                        .pt_1()
                        .text_size(px(11.))
                        .text_color(c(p.ui_muted))
                        .child("Search scope")
                        .into_any_element(),
                ];
                items.extend(
                    ferris_idea_languages::syntax::SearchContext::ALL.map(|ctx| {
                        entry(
                            format!("find-context-{}", ctx.label()),
                            bar.context == ctx,
                            ctx.label().into(),
                            String::new(),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(b) = this.find.as_mut() {
                                b.context = ctx;
                                b.menu = None;
                                b.searched = None;
                            }
                            this.refind(true, cx);
                        }))
                        .into_any_element()
                    }),
                );
                items
            }
            FindMenu::More => {
                let action = |id: &'static str, title: &'static str| {
                    entry(format!("find-more-{id}"), false, title.into(), shortcut(id))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(b) = this.find.as_mut() {
                                b.menu = None;
                            }
                            if let Some(editor) = this.active_editor() {
                                editor.update(cx, |e, cx| e.run_action(id, cx));
                            }
                            this.focus_active(window, cx);
                            cx.notify();
                        }))
                        .into_any_element()
                };
                vec![
                    entry(
                        "find-more-window".into(),
                        false,
                        "Open Results in Find Window".into(),
                        String::new(),
                    )
                    .on_click(
                        cx.listener(|this, _, window, cx| this.find_bar_to_window(window, cx)),
                    )
                    .into_any_element(),
                    div()
                        .px_2()
                        .pt_1()
                        .text_size(px(11.))
                        .text_color(c(p.ui_muted))
                        .child("Multiple carets")
                        .into_any_element(),
                    action("SelectNextOccurrence", "Add Selection for Next Occurrence"),
                    action("UnselectPreviousOccurrence", "Unselect Occurrence"),
                    action("SelectAllOccurrences", "Select All Occurrences"),
                    entry(
                        "find-more-scroll".into(),
                        bar.scroll_while_typing,
                        "Scroll to Results During Typing".into(),
                        String::new(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(b) = this.find.as_mut() {
                            b.scroll_while_typing = !b.scroll_while_typing;
                            b.menu = None;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                ]
            }
        };
        let left = match menu {
            FindMenu::History => px(30.),
            _ => px(330.),
        };
        // Drawn above the editor, not clipped by the bar (anchored under it).
        gpui::deferred(
            gpui::anchored()
                .anchor(gpui::Anchor::TopLeft)
                .offset(gpui::point(left, px(HEADER_HEIGHT)))
                .snap_to_window()
                .child(
                    div()
                        .id("find-menu")
                        .occlude()
                        .w(px(320.))
                        .p_1()
                        .bg(c(p.popup))
                        .border_1()
                        .border_color(c(p.popup_border))
                        .rounded(px(6.))
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .children(items),
                ),
        )
        .into_any_element()
    }

    /// Adds the bar's query to the recent searches (SPEC-0065 v4 behaviour 10).
    pub(super) fn remember_find_query(&mut self, cx: &gpui::App) {
        let Some(bar) = self.find.as_ref() else {
            return;
        };
        let q = bar.query.read(cx).state.buffer.text();
        if q.trim().is_empty() {
            return;
        }
        self.find_history.retain(|h| *h != q);
        self.find_history.insert(0, q);
        self.find_history.truncate(20);
    }

    /// Inserts a line break into the query: a search over several lines (v4 behaviour 11).
    pub(super) fn find_new_line(&mut self, cx: &mut Context<Self>) {
        if let Some(field) = self.find.as_ref().map(|b| b.query.clone()) {
            field.update(cx, |q, cx| {
                let r = q.state.carets.primary().range();
                q.replace_ranges(&[(r, "\n".into())], cx);
            });
        }
    }

    /// Searches in the editor's selection, or everywhere again (`ToggleInSelection`, v4
    /// behaviour 12).
    pub(super) fn toggle_in_selection(&mut self, cx: &mut Context<Self>) {
        let selection = self
            .active_editor()
            .map(|e| e.read(cx).state.carets.primary().range())
            .filter(|r| !r.is_empty());
        if let Some(b) = self.find.as_mut() {
            b.in_selection = match b.in_selection {
                Some(_) => None,
                None => selection,
            };
            b.menu = None;
            b.searched = None;
        }
        self.refind(false, cx);
    }

    /// Leaves the current match out of Replace All and goes to the next one (v4 behaviour 17).
    pub(super) fn exclude_current(&mut self, cx: &mut Context<Self>) {
        if let Some(b) = self.find.as_mut()
            && let Some(r) = b.state.current_range()
        {
            b.excluded.push(r.start);
        }
        self.find_step(true, cx);
    }

    /// Shows the bar's search in the Find in Files panel, limited to this file and kept open
    /// (v4 behaviour 15).
    pub(super) fn find_bar_to_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bar) = self.find.as_mut() else {
            return;
        };
        bar.menu = None;
        let query = bar.query_of(cx);
        let file = self
            .active_path()
            .and_then(|p| p.strip_prefix(&self.root).ok().map(Path::to_path_buf));
        self.open_find_in_files(window, cx);
        if let Some(view) = self.find_in_files.clone() {
            view.update(cx, |v, cx| {
                v.set_options(query.match_case, query.whole_words, query.regex, cx);
                v.set_query(&query.pattern, cx);
                if let Some(file) = file {
                    v.set_directory(&file.to_string_lossy(), cx);
                }
                v.set_pinned(true, cx);
            });
        }
    }

    /// Enter, Shift+Enter and Escape in the find bar (behaviours 3 and 6); ⌘⇧↩ inserts a line
    /// break (v4 behaviour 11).
    pub(super) fn on_find_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let k = &event.keystroke;
        let plain = !k.modifiers.control && !k.modifiers.alt && !k.modifiers.platform;
        let in_replace = self
            .find
            .as_ref()
            .and_then(|b| b.replace.as_ref())
            .is_some_and(|r| r.read(cx).focus().is_focused(window));
        let new_line = k.key == "enter"
            && k.modifiers.shift
            && (k.modifiers.platform || k.modifiers.control)
            && !in_replace;
        let m = &k.modifiers;
        let history_key = Keystroke::from_platform(&k.key, m.control, m.alt, m.shift, m.platform)
            .is_some_and(|s| {
                crate::keymaps::current()
                    .actions_for(&s, None)
                    .contains(&"ShowSearchHistory")
            });
        match k.key.as_str() {
            _ if new_line => self.find_new_line(cx),
            "enter" if plain && in_replace && !k.modifiers.shift => self.replace_current(cx),
            "enter" if plain => {
                self.remember_find_query(cx);
                self.find_step(!k.modifiers.shift, cx)
            }
            "tab" if plain => {
                // Tab moves between the query and the replacement field.
                let Some(bar) = self.find.as_ref() else {
                    return;
                };
                let Some(field) = bar.replace.clone() else {
                    return;
                };
                let target = if in_replace { bar.query.clone() } else { field };
                window.focus(&target.read(cx).focus(), cx);
            }
            "escape" if plain && self.find.as_ref().is_some_and(|b| b.menu.is_some()) => {
                if let Some(b) = self.find.as_mut() {
                    b.menu = None;
                }
                cx.notify();
            }
            "escape" if plain && !k.modifiers.shift => self.close_find(window, cx),
            // The recent searches open on the key of `ShowSearchHistory` in the keymap in use
            // (⌥↓ in the bundled keymaps; SPEC-0065 v5 behaviour 19).
            _ if history_key => {
                self.show_search_history(cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}
