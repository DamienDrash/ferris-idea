//! The Terminal tool window's tabs and panes in the workbench: open, split, focus, rename, close,
//! save and restore. Moved out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use ferris_idea_i18n::t;

/// A tab's name as the window says it: the one a new tab is given, "Local" or "Local (2)", is in
/// the window's language; the saved tabs and the MCP tools keep it.
pub(crate) fn shown_tab(name: &str) -> String {
    match name.strip_prefix("Local") {
        Some(rest) if rest.is_empty() || rest.starts_with(" (") => {
            format!("{}{rest}", t!("frame-terminal-local"))
        }
        _ => name.to_owned(),
    }
}

impl WorkbenchView {
    /// Shows the terminal tool window and focuses it, or hides it when it already has focus
    /// (`ActivateTerminalToolWindow`, SPEC-0062 behaviour 5); the first time the saved tabs come
    /// back (SPEC-0205 behaviour 6).
    pub(super) fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self
            .terminal()
            .is_some_and(|t| t.read(cx).focus().is_focused(window));
        if self.show_terminal && (focused || self.terminals.is_empty()) {
            self.show_terminal = false;
            self.focus_active(window, cx);
        } else if self.only_watches_terminals() {
            // A shell of its own would be refused (`SPEC-0323` v29 behaviour 114).
            self.show_terminal = true;
            self.focus_term_strip(window, cx);
        } else {
            if self.terminals.is_empty() && !self.restore_terminals(window, cx) {
                self.add_terminal_tab(None, None, window, cx);
            }
            self.show_terminal = true;
            self.focus_terminal(window, cx);
        }
        cx.notify();
    }

    /// Focuses the shell with focus in the tab shown.
    pub(super) fn focus_terminal(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(t) = self.terminal() {
            window.focus(&t.read(cx).focus(), cx);
        }
    }

    /// Opens another terminal tab with a new shell and shows it (`Terminal.NewTab`, ⌘T in the
    /// terminal; SPEC-0062 v2 behaviour 7).
    pub fn new_terminal_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The saved tabs come back first; the new one is added to them.
        self.restore_terminals(window, cx);
        self.add_terminal_tab(None, None, window, cx);
        self.show_terminal = true;
        self.focus_terminal(window, cx);
        self.save_terminals(cx);
        cx.notify();
    }

    /// Opens a private tab (`SPEC-0368` behaviour 12a) with a local shell and types `command`
    /// into it without running it: the person presses Return. The tab is never shared, attached,
    /// saved or read by a tool, is masked in screenshots, and its screen and scrollback are
    /// overwritten when it closes.
    pub fn open_private_terminal(
        &mut self,
        command: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.restore_terminals(window, cx);
        let root = self.root.clone();
        let view = cx.new(|cx| {
            let mut v = TerminalView::new(root, cx);
            v.make_private();
            v.send_text(command);
            v
        });
        self.add_terminal_tab(
            Some(view),
            Some(crate::claude_token::private_tab()),
            window,
            cx,
        );
        self.show_terminal = true;
        self.focus_terminal(window, cx);
        self.save_terminals(cx);
        cx.notify();
    }

    /// Adds a tab with one shell (`view`, else the user's shell in the project folder) and shows
    /// it; `name` instead of the next "Local (n)" (a container's exec, SPEC-0240).
    pub(super) fn add_terminal_tab(
        &mut self,
        view: Option<Entity<TerminalView>>,
        name: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        // A remote project's terminals run on its host (SPEC-0318 v2 detail 2).
        let view = view.or_else(|| self.remote_terminal_view(".", cx));
        let view = view.unwrap_or_else(|| cx.new(|cx| TerminalView::new(root, cx)));
        let name = name.unwrap_or_else(|| match self.remote_project() {
            Some((host, _)) if self.files_elsewhere() => {
                remote_host::host_tab_name(&host, &self.terminal_tabs())
            }
            _ => ferris_idea_terminal::next_tab_name(&self.terminal_tabs()),
        });
        let pane = self.terminal_pane(view, window, cx);
        self.terminals.push(TerminalTab {
            name,
            panes: vec![pane],
            side_by_side: true,
            active: 0,
        });
        self.terminal_tab = self.terminals.len() - 1;
        self.sync_terminal_labels(cx);
    }

    /// Wraps `view` as a shell of a tab and listens to its keys and its end.
    pub(super) fn terminal_pane(
        &mut self,
        view: Entity<TerminalView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> TerminalPane {
        let events = cx.subscribe_in(
            &view,
            window,
            |this, view, event: &crate::terminal_view::TerminalEvent, window, cx| match event {
                crate::terminal_view::TerminalEvent::NewTab => this.new_terminal_tab(window, cx),
                crate::terminal_view::TerminalEvent::Close => {
                    this.close_terminal_view(view, window, cx)
                }
                crate::terminal_view::TerminalEvent::Split(side_by_side) => {
                    if let Some((tab, pane)) = this.locate_terminal(view) {
                        this.terminal_tab = tab;
                        this.terminals[tab].active = pane;
                    }
                    this.split_terminal(*side_by_side, window, cx);
                }
                crate::terminal_view::TerminalEvent::FocusSibling(forward) => {
                    this.focus_terminal_sibling(*forward, window, cx)
                }
                crate::terminal_view::TerminalEvent::ContextMenu(at) => {
                    if let Some((tab, pane)) = this.locate_terminal(view) {
                        this.terminal_tab = tab;
                        this.terminals[tab].active = pane;
                    }
                    this.open_context_menu(MenuPlace::Terminal, None, *at, cx);
                }
                crate::terminal_view::TerminalEvent::OpenFile(path, line, column) => {
                    this.open(path, window, cx);
                    if let (Some(line), Some(e)) = (line, this.active_editor()) {
                        let column = column.unwrap_or(1);
                        e.update(cx, |e, cx| e.go_to(line - 1, column - 1, cx));
                    }
                    this.focus_active(window, cx);
                }
            },
        );
        // A click into a shell makes it the one with focus of its tab.
        let focus = view.read(cx).focus();
        let focused = cx.on_focus(&focus, window, {
            let view = view.clone();
            move |this, _, cx| {
                if let Some((tab, pane)) = this.locate_terminal(&view) {
                    this.terminals[tab].active = pane;
                    cx.notify();
                }
            }
        });
        TerminalPane {
            view,
            group: 0,
            _events: [events, focused],
        }
    }

    /// Tab and position of the shell `view`.
    pub(super) fn locate_terminal(&self, view: &Entity<TerminalView>) -> Option<(usize, usize)> {
        self.terminals
            .iter()
            .enumerate()
            .find_map(|(i, t)| t.panes.iter().position(|p| &p.view == view).map(|j| (i, j)))
    }

    /// Starts a shell next to the one with focus, in its current folder: to the right
    /// (`side_by_side`) or below (`Terminal.SplitVertically`/`SplitHorizontally`, ⌘D/⇧⌘D;
    /// SPEC-0205 behaviour 3). The tab's first split decides the outer direction; a split across
    /// it stacks the new shell in the cell of the one with focus (D47).
    pub fn split_terminal(
        &mut self,
        side_by_side: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.terminal() else {
            return;
        };
        if current.read(cx).is_watched() {
            self.status = Some(t!("small-foreign-terminal"));
            cx.notify();
            return;
        }
        let cwd = current.read(cx).current_dir();
        // The host shell's folder is not known here: a split starts in the project folder.
        let view = match self.remote_terminal_view(".", cx) {
            Some(v) => v,
            None => cx.new(|cx| TerminalView::new(cwd, cx)),
        };
        let mut pane = self.terminal_pane(view, window, cx);
        let tab = &mut self.terminals[self.terminal_tab];
        if tab.panes.len() == 1 {
            tab.side_by_side = side_by_side;
        }
        let groups: Vec<usize> = tab.panes.iter().map(|p| p.group).collect();
        let (at, group) = ferris_idea_terminal::split_position(
            &groups,
            tab.active,
            tab.side_by_side,
            side_by_side,
        );
        pane.group = group;
        tab.active = at;
        tab.panes.insert(at, pane);
        self.focus_terminal(window, cx);
        self.save_terminals(cx);
        cx.notify();
    }

    /// Focuses the next or previous shell of the tab shown (`Terminal.NextSplitter`,
    /// `Terminal.PrevSplitter`, ⌥⌘→/⌥⌘←).
    pub fn focus_terminal_sibling(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.terminals.get_mut(self.terminal_tab) else {
            return;
        };
        let n = tab.panes.len();
        tab.active = if forward {
            (tab.active + 1) % n
        } else {
            (tab.active + n - 1) % n
        };
        self.focus_terminal(window, cx);
        cx.notify();
    }

    /// Closes the shell `view` (⌘W or its program ended; SPEC-0205 behaviours 4 and 5): its tab
    /// closes with its last shell.
    pub(super) fn close_terminal_view(
        &mut self,
        view: &Entity<TerminalView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((i, j)) = self.locate_terminal(view) else {
            return;
        };
        if self.terminals[i].panes.len() == 1 {
            self.close_terminal_tab(i, window, cx);
            return;
        }
        let tab = &mut self.terminals[i];
        tab.panes.remove(j);
        if j < tab.active || tab.active >= tab.panes.len() {
            tab.active = tab.active.saturating_sub(1);
        }
        if i == self.terminal_tab {
            self.focus_terminal(window, cx);
        }
        self.save_terminals(cx);
        cx.notify();
    }

    /// Shows terminal tab `i`.
    pub fn select_terminal_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if i < self.terminals.len() {
            self.terminal_tab = i;
            self.focus_terminal(window, cx);
            cx.notify();
        }
    }

    /// Closes terminal tab `i` and ends its shells; the window hides with the last tab (× on the
    /// tab, ⌘W on its last shell; SPEC-0205 behaviour 4).
    pub fn close_terminal_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if i >= self.terminals.len() {
            return;
        }
        // Dropping the tab drops its subscriptions and ends its shells.
        self.terminals.remove(i);
        self.terminal_rename = None;
        if self.terminals.is_empty() {
            self.terminal_tab = 0;
            self.show_terminal = false;
            self.focus_active(window, cx);
        } else {
            self.terminal_tab = self.terminal_tab.min(self.terminals.len() - 1);
            if i < self.terminal_tab {
                self.terminal_tab -= 1;
            }
            self.focus_terminal(window, cx);
        }
        self.save_terminals(cx);
        // Once no private tab is left, the Connect sheet knows it, and Settings that stepped
        // aside for the tab comes back.
        if !self
            .terminals
            .iter()
            .any(|t| t.panes.iter().any(|p| p.view.read(cx).is_private()))
        {
            if let Some(agents) = self.ai_chat.as_ref().and_then(|c| c.read(cx).agents_view()) {
                agents.update(cx, |a, _| a.claude_token_tab_closed());
            }
            self.restore_settings(window, cx);
        }
        cx.notify();
    }

    /// Closes every private tab (Close Tab in the Connect sheet, `SPEC-0368` behaviour 12a); their
    /// screens are overwritten as their views go.
    pub fn close_private_terminals(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Some(i) = self
            .terminals
            .iter()
            .position(|t| t.panes.iter().any(|p| p.view.read(cx).is_private()))
        {
            self.close_terminal_tab(i, window, cx);
        }
    }

    /// Turns the name of tab `i` into a field with the name selected (double click,
    /// `Terminal.RenameSession`; SPEC-0205 behaviour 2).
    pub fn start_terminal_rename(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.terminals.get(i) else {
            return;
        };
        let name = tab.name.clone();
        let field = cx.new(EditorView::field);
        field.update(cx, |f, cx| {
            f.set_text_selected(&name, cx);
        });
        let focus = field.read(cx).focus();
        window.focus(&focus, cx);
        // Leaving the field cancels.
        let blur = cx.on_blur(&focus, window, |this, _, cx| {
            this.terminal_rename = None;
            cx.notify();
        });
        self.terminal_rename = Some((i, field, blur));
        cx.notify();
    }

    /// Ends the rename: Enter keeps a non-empty name, Escape cancels.
    pub(super) fn finish_terminal_rename(
        &mut self,
        keep: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((i, field, _blur)) = self.terminal_rename.take() else {
            return;
        };
        if keep {
            let name = field.read(cx).state.buffer.text();
            self.rename_terminal_tab(i, &name, cx);
        }
        self.focus_terminal(window, cx);
        cx.notify();
    }

    /// Renames tab `i`; an empty name keeps the old one.
    pub fn rename_terminal_tab(&mut self, i: usize, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        if let Some(tab) = self.terminals.get_mut(i)
            && !name.is_empty()
        {
            tab.name = name.to_owned();
            self.save_terminals(cx);
            cx.notify();
        }
    }

    /// The field editing a tab's name, while it is shown (for tests).
    pub fn terminal_rename_field(&self) -> Option<Entity<EditorView>> {
        self.terminal_rename.as_ref().map(|(_, f, _)| f.clone())
    }

    /// The tabs as saved: names, splits and per shell its folder and last lines; SSH terminals are
    /// left out (SPEC-0205 behaviour 6).
    pub fn saved_terminals(&self, cx: &gpui::App) -> ferris_idea_terminal::SavedTerminals {
        ferris_idea_terminal::SavedTerminals {
            tabs: self
                .terminals
                .iter()
                .filter_map(|t| {
                    let shells: Vec<_> = t
                        .panes
                        .iter()
                        // An agent's terminal is not saved: its agent does not come back with it,
                        // and its lines are the agent's conversation (SPEC-0357 v2 behaviour 13).
                        .filter(|p| {
                            !self
                                .agent_terminals
                                .iter()
                                .any(|(_, w)| w.upgrade().is_some_and(|v| v == p.view))
                        })
                        .map(|p| (p.view.read(cx), p.group))
                        // A private tab is never saved (`SPEC-0368` behaviour 12a).
                        .filter(|(v, _)| v.is_local() && !v.is_private())
                        .map(|(v, group)| ferris_idea_terminal::SavedShell {
                            group: Some(group),
                            ..ferris_idea_terminal::SavedShell::new(
                                v.current_dir(),
                                v.history_lines(ferris_idea_terminal::SAVED_LINES),
                            )
                        })
                        .collect();
                    (!shells.is_empty()).then(|| ferris_idea_terminal::SavedTab {
                        name: t.name.clone(),
                        side_by_side: t.side_by_side,
                        shells,
                    })
                })
                .collect(),
        }
    }

    /// Writes the tabs to `.ferris-idea/terminal-sessions.json`; before the saved ones came back
    /// they stay untouched.
    pub(super) fn save_terminals(&self, cx: &gpui::App) {
        self.sync_terminal_labels(cx);
        // Host terminals live with their session; their text is not written here.
        if self.terminals_restored && !self.files_elsewhere() {
            let saved = self.saved_terminals(cx);
            // The shells' last lines are state of one user and may hold secrets: the generated
            // ignore file lists them before they are written (`SPEC-0069` behaviour 3a).
            if !saved.tabs.is_empty() {
                ferris_idea_core::local_state::refresh_local_state_ignore(&self.root);
            }
            let _ = saved.save(&self.root);
        }
    }

    /// Starts the saved tabs again as when the project opens (for the self-test).
    pub fn reload_saved_terminals(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminals_restored = false;
        if self.restore_terminals(window, cx) {
            self.show_terminal = true;
            self.focus_terminal(window, cx);
        }
        cx.notify();
    }

    /// Starts the saved tabs with their names, splits, folders and lines; false when there are
    /// none (SPEC-0205 behaviour 6).
    pub fn restore_terminals(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.terminals_restored {
            return false;
        }
        self.terminals_restored = true;
        let saved = ferris_idea_terminal::SavedTerminals::load(&self.root);
        for tab in saved.tabs.into_iter().filter(|t| !t.shells.is_empty()) {
            let panes = tab
                .shells
                .into_iter()
                .enumerate()
                .map(|(i, shell)| {
                    let cwd = shell.start_dir(&self.root);
                    let group = shell.group.unwrap_or(i);
                    let view = cx.new(|cx| TerminalView::new(cwd, cx).with_history(shell.lines));
                    TerminalPane {
                        group,
                        ..self.terminal_pane(view, window, cx)
                    }
                })
                .collect();
            self.terminals.push(TerminalTab {
                name: tab.name,
                panes,
                side_by_side: tab.side_by_side,
                active: 0,
            });
        }
        self.terminal_tab = 0;
        !self.terminals.is_empty()
    }
}
