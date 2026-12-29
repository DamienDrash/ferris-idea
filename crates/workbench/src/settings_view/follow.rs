//! An open Settings dialog shows what changed elsewhere, in another window or in the settings file,
//! and keeps what the person is typing (`SPEC-0129` v10 behaviour 13).

use ferris_idea_core::{IdeSettings, with_changes};
use gpui::{App, Context};

use super::{AI_COMPLETION_ENDPOINT, AI_COMPLETION_MODEL, AI_ENDPOINT, AI_MODEL, SettingsView};

impl SettingsView {
    /// The text of the Protected branches field.
    pub fn protected_text(&self, cx: &App) -> String {
        self.protected.read(cx).state.buffer.text()
    }

    /// Types `text` into the Protected branches field in place of what it holds; not applied.
    pub fn set_protected_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.protected.update(cx, |f, cx| f.set_text(text, cx));
    }

    /// Takes the settings in effect when somebody else changed them. "Revert changes" and the draft
    /// of Sessions and agents take that change too, so neither puts it back.
    pub(super) fn follow_settings(&mut self, cx: &mut Context<Self>) {
        let was = self.ide.clone();
        self.ide = crate::appearance::ide_settings(cx);
        // A change of this dialog is in its own copy already.
        if was == self.ide {
            return;
        }
        if let Ok(opened) = with_changes(&self.opened, &was, &self.ide) {
            self.opened = opened;
        }
        self.theme_shown = crate::palette::current_theme();
        self.undo_keeps(&was);
        if let Some(draft) = self.ai_sessions_draft.take() {
            let mut whole = self.ide.clone();
            whole.ai.sessions = draft.clone();
            let draft = with_changes(&whole, &was, &self.ide).map_or(draft, |s| s.ai.sessions);
            self.ai_sessions_draft = (draft != self.ide.ai.sessions).then_some(draft);
        }
        self.fields_follow(&was, cx);
        cx.notify();
    }

    /// Text fields that show the value of `was` show the value of now; one the person is typing in
    /// keeps its text.
    pub(super) fn fields_follow(&mut self, was: &IdeSettings, cx: &mut Context<Self>) {
        let now = self.ide.clone();
        let shell = |s: &IdeSettings| s.terminal.shell.clone().unwrap_or_default();
        let spacing = |s: &IdeSettings| format!("{:.1}", s.editor.line_spacing);
        let fields = [
            (&self.shell, shell(was), shell(&now)),
            (
                &self.protected,
                was.vcs.protected_branches.clone(),
                now.vcs.protected_branches.clone(),
            ),
            (
                &self.font_fields[0],
                was.editor.font_size.to_string(),
                now.editor.font_size.to_string(),
            ),
            (&self.font_fields[1], spacing(was), spacing(&now)),
            (
                &self.ai_fields[AI_ENDPOINT],
                was.ai.endpoint.clone(),
                now.ai.endpoint.clone(),
            ),
            (
                &self.ai_fields[AI_MODEL],
                was.ai.model.clone(),
                now.ai.model.clone(),
            ),
            (
                &self.ai_fields[AI_COMPLETION_MODEL],
                was.ai.completion_model.clone(),
                now.ai.completion_model.clone(),
            ),
            (
                &self.ai_fields[AI_COMPLETION_ENDPOINT],
                was.ai.completion_endpoint.clone(),
                now.ai.completion_endpoint.clone(),
            ),
        ];
        for (field, was, now) in fields {
            if was != now && field.read(cx).state.buffer.text().trim() == was.trim() {
                field.clone().update(cx, |f, cx| f.set_text(&now, cx));
            }
        }
    }
}
