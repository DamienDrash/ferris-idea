//! Tab in the Commit window (`SPEC-0063` v12 behaviour 24): round the file list, Amend, the
//! message, the two buttons and the open options, and the keys of the list.

use gpui::{App, Context, FocusHandle, KeyDownEvent, Window};

use super::{CommitPlace, CommitView};
use crate::commit_model::RowKind;

/// The focus of the controls below the list.
pub(super) struct Stops {
    pub amend: FocusHandle,
    pub commit: FocusHandle,
    pub push: FocusHandle,
}

impl Stops {
    pub fn new(cx: &App) -> Self {
        Self {
            amend: cx.focus_handle(),
            commit: cx.focus_handle(),
            push: cx.focus_handle(),
        }
    }
}

impl CommitView {
    /// Tab's round, from top to bottom. The Git workspace shows the files in a list of its own.
    fn round(&self, cx: &App) -> Vec<FocusHandle> {
        let mut round = Vec::new();
        if self.live == CommitPlace::ToolWindow {
            round.push(self.focus.clone());
        }
        if self.last.is_some() {
            round.push(self.stops.amend.clone());
        }
        round.push(self.focus(cx));
        round.push(self.stops.commit.clone());
        round.push(self.stops.push.clone());
        if self.options_open {
            round.push(self.author.read(cx).focus());
        }
        round
    }

    /// Tab, ⇧Tab and, in the list, Up, Down and Space; whether the key was one of them.
    pub(super) fn focus_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let m = &event.keystroke.modifiers;
        if m.platform || m.control || m.alt || self.composing(cx) {
            return false;
        }
        let in_list = self.focus.is_focused(window) && !m.shift;
        match event.keystroke.key.as_str() {
            "tab" => {
                let round = self.round(cx);
                let Some(at) = round.iter().position(|f| f.is_focused(window)) else {
                    return false;
                };
                let step = if m.shift { round.len() - 1 } else { 1 };
                let to = &round[(at + step) % round.len()];
                window.focus(to, cx);
                if *to == self.focus && self.current.is_none() {
                    self.step_file(true, cx);
                }
            }
            "up" | "down" if in_list => self.step_file(event.keystroke.key == "down", cx),
            "space" if in_list => {
                if let Some(path) = self.current.clone() {
                    self.list.toggle(&path);
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Selects the next or the previous file of the list, the first one without a selection.
    fn step_file(&mut self, down: bool, cx: &mut Context<Self>) {
        let files: Vec<String> = self
            .rows()
            .into_iter()
            .filter(|r| matches!(r.kind, RowKind::File { .. }))
            .map(|r| r.key)
            .collect();
        let at = files.iter().position(|f| Some(f) == self.current.as_ref());
        let to = match at {
            Some(i) if down => (i + 1).min(files.len() - 1),
            Some(i) => i.saturating_sub(1),
            None => 0,
        };
        if let Some(path) = files.get(to) {
            self.click(path, false, cx);
        }
    }
}
