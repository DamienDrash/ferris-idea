//! Approve and Run by keyboard (`SPEC-0096` v10 behaviour 12): Tab goes from the window to the button
//! and back, Up and Down scroll the script, and only the person's own fresh key presses.

use gpui::{Context, KeyDownEvent, ScrollHandle, Window, px};

use super::{ServicesEvent, ServicesView};
use crate::dialog_keys::{Control, DialogKey, DialogKeys};
use crate::tool_keys::NotYours;

/// How far a key scrolls the script: two lines.
const STEP: f32 = 36.;
/// How far a page key scrolls it: less than the height it is shown in.
const PAGE: f32 = 140.;

/// The keyboard focus of the banner.
#[derive(Default)]
pub(super) struct ScriptKeys {
    pub(super) keys: DialogKeys,
    pub(super) scroll: ScrollHandle,
    /// Why a key was refused at the button.
    pub(super) refused: Option<NotYours>,
    /// Counts the runs: a button reached above one script does not approve the next one.
    run: usize,
}

impl ScriptKeys {
    /// Another run ended: its script, if one waits, is another question.
    pub(super) fn next(&mut self) {
        self.run += 1;
        self.scroll = ScrollHandle::new();
        self.refused = None;
    }

    /// The button with the frame that shows the focus.
    pub(super) fn framed(&self, button: impl gpui::IntoElement) -> gpui::Div {
        self.keys.framed(&self.button(), button)
    }

    /// The name the focus knows the button by.
    fn button(&self) -> String {
        format!("approve-{}", self.run)
    }
}

impl ServicesView {
    /// Whether the Response tab shows a script that waits for the person.
    fn script_waits(&self) -> bool {
        self.pending_script.is_some()
            && self.response.is_some()
            && self.tab == self.results.len() + 1
            && self.shown_index().is_none()
    }

    /// The banner follows the focus; when the button goes, the tool window keeps it.
    pub(super) fn sync_script_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let controls = self.script_controls();
        if self.script.keys.follow(&controls, window, cx) {
            window.focus(&self.focus, cx);
        }
    }

    fn script_controls(&self) -> Vec<Control> {
        let button = || Control::button(self.script.button()).decides(true);
        self.script_waits().then(button).into_iter().collect()
    }

    /// The keys of the banner, before the window's own.
    pub(super) fn on_script_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_script_keys(window, cx);
        let controls = self.script_controls();
        let inside = self.script.keys.focused().is_some();
        if controls.is_empty() || !(inside || self.focus.is_focused(window)) {
            return;
        }
        let k = &event.keystroke;
        if !inside && (k.key != "tab" || k.modifiers.modified() && !k.modifiers.shift) {
            return;
        }
        let page = match k.key.as_str() {
            _ if !inside || k.modifiers.modified() => None,
            "up" => Some(-STEP),
            "down" => Some(STEP),
            "pageup" => Some(-PAGE),
            "pagedown" => Some(PAGE),
            _ => None,
        };
        if !inside {
            self.script.refused = None;
            self.script.keys.wait();
        }
        if let Some(by) = page {
            let scroll = &self.script.scroll;
            let mut at = scroll.offset();
            at.y = (at.y - px(by)).clamp(-scroll.max_offset().y, px(0.));
            scroll.set_offset(at);
        } else if inside && matches!(k.key.as_str(), "tab" | "escape") {
            // One button: Tab, Shift+Tab and Escape go back to the window.
            window.focus(&self.focus, cx);
        } else {
            match self.script.keys.key(event, &controls, window, cx) {
                DialogKey::Pass | DialogKey::Close => return,
                DialogKey::Taken => {}
                DialogKey::Refused(why) => self.script.refused = Some(why),
                DialogKey::Press(_) => cx.emit(ServicesEvent::ApproveScript),
            }
        }
        cx.stop_propagation();
        cx.notify();
    }
}
