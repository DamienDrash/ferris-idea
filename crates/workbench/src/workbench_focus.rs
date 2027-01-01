//! The keyboard focus of the main window (`SPEC-0275` v26 behaviour 28c): it is always on something
//! drawn. A key goes along the path of the focused element; with none, or one that is not drawn
//! (the tree of a hidden Project window), it ends at the window's root, above the workbench, and
//! no shortcut works.

use gpui::{App, Context, FocusHandle, Focusable as _, Window};

use super::{ToolWindow, WorkbenchView};

impl WorkbenchView {
    /// Where the focus rests without a tool window: the active editor, else the shown project
    /// tree, else the empty editor area.
    pub(super) fn resting_focus(&self, cx: &App) -> FocusHandle {
        if let Some(overview) = self.overview_in_front() {
            return overview.read(cx).focus();
        }
        if let Some(preview) = self.preview_alone(cx) {
            return preview;
        }
        match self.active_editor() {
            Some(e) => e.read(cx).focus(),
            None if self.tool_window_shown(ToolWindow::Project) => self.tree_focus.clone(),
            None => self.frame_focus.clone(),
        }
    }

    /// Hides the tool window that has the keyboard focus and focuses the editor (`SPEC-0167` v8
    /// behaviour 20); false when none has it.
    pub(super) fn hide_focused_window(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(w) = self.focused_tool_window(window, cx) else {
            return false;
        };
        self.hide_tool_window(w);
        self.focus_active(window, cx);
        cx.notify();
        true
    }

    /// The key of `HideActiveWindow` in a tool window, before the window's own Escape takes it.
    /// The Terminal decides itself which keys are the shell's (`SPEC-0062` behaviour 8).
    pub(super) fn hide_key(
        &mut self,
        k: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let m = &k.modifiers;
        let bound = ferris_idea_ui::keymap::Keystroke::from_platform(
            &k.key, m.control, m.alt, m.shift, m.platform,
        )
        .is_some_and(|s| {
            crate::keymaps::current()
                .actions_for(&s, None)
                .contains(&"HideActiveWindow")
        });
        if !bound || self.focused_tool_window(window, cx) == Some(ToolWindow::Terminal) {
            return false;
        }
        self.hide_focused_window(window, cx)
    }

    /// Checks the focus once the frame being built is drawn. A focus that is not in it gets one
    /// more frame, for what was opened meanwhile; then it moves to something drawn. A dialog, a
    /// popup or a question of the toolkit that holds the focus is drawn and keeps it. Frames are
    /// counted, not checks: two frames of one update are both checked after it, when a popup
    /// opened behind them has not been drawn yet.
    pub(super) fn keep_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_frame += 1;
        let frame = self.focus_frame;
        cx.defer_in(window, move |this, window, cx| {
            let held = window.focused(cx);
            if held.as_ref().is_some_and(|f| f.is_rendered(window)) {
                this.undrawn_focus = None;
                return;
            }
            match &this.undrawn_focus {
                Some((since, focus)) if *focus == held && frame > *since => {
                    this.undrawn_focus = None;
                    this.focus_drawn(window, cx);
                }
                _ => {
                    this.undrawn_focus = Some((this.focus_frame, held));
                    cx.notify();
                }
            }
        });
    }

    /// What can have the focus in the editor area: the view over the editors, the active editor.
    fn in_editor_area(&self, cx: &App) -> [Option<FocusHandle>; 7] {
        [
            self.merge.as_ref().map(|v| v.read(cx).focus()),
            self.er.as_ref().map(|v| v.read(cx).focus()),
            self.inbox.as_ref().map(|v| v.read(cx).focus()),
            self.history.as_ref().map(|v| v.read(cx).focus()),
            self.diff.as_ref().map(|v| v.read(cx).focus()),
            self.overview_in_front().map(|v| v.read(cx).focus()),
            self.preview_alone(cx)
                .or_else(|| self.active_editor().map(|e| e.read(cx).focus_handle(cx))),
        ]
    }

    /// Focuses what the editor area shows, else the empty area (behaviour 28d).
    pub(super) fn focus_editor_area(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut stops = self.in_editor_area(cx).into_iter().flatten();
        let to = stops.find(|f| f.is_rendered(window));
        window.focus(&to.unwrap_or_else(|| self.frame_focus.clone()), cx);
    }

    /// Focuses the first of these that the last frame shows: the view over the editors, the
    /// active editor, the tool window used last, the project tree, the empty editor area.
    pub(super) fn focus_drawn(&self, window: &mut Window, cx: &mut Context<Self>) {
        let after = [
            self.last_tool_window
                .get()
                .filter(|w| self.tool_window_shown(*w))
                .and_then(|w| self.tool_window_focus(w, cx)),
            Some(self.tree_focus.clone()),
        ];
        let to = self
            .in_editor_area(cx)
            .into_iter()
            .chain(after)
            .flatten()
            .find(|f| f.is_rendered(window))
            .unwrap_or_else(|| self.frame_focus.clone());
        window.focus(&to, cx);
    }
}
