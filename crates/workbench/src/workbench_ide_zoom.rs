//! Zoom IDE (`SPEC-0061` v20 behaviour 69): the actions `ZoomInIdeAction`, `ZoomOutIdeAction`
//! and `ResetIdeScaleAction` zoom every window of Ferris IDEA as a whole, in fixed steps, and the
//! zoom is kept in the settings (`appearance.ide_zoom`).

use ferris_idea_i18n::t;
use gpui::{Context, Window};

use super::WorkbenchView;

/// The zoom steps in percent, smallest first; 100 is no zoom.
pub const ZOOM_STEPS: [u16; 11] = [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200];

/// The next step up (`up`) or down from `percent`; a value between two steps goes to the nearer
/// one in that direction, and the ends stay where they are.
pub fn zoom_step(percent: u16, up: bool) -> u16 {
    if up {
        ZOOM_STEPS
            .iter()
            .copied()
            .find(|s| *s > percent)
            .unwrap_or(ZOOM_STEPS[ZOOM_STEPS.len() - 1])
    } else {
        ZOOM_STEPS
            .iter()
            .rev()
            .copied()
            .find(|s| *s < percent)
            .unwrap_or(ZOOM_STEPS[0])
    }
}

/// The status text after a zoom action.
pub fn zoom_note(percent: u16) -> String {
    t!("small-zoom", percent = percent)
}

impl WorkbenchView {
    /// The zoom actions by id; false for another id.
    pub(super) fn run_zoom_action(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let now = crate::palette::ide_zoom();
        let to = match id {
            "ZoomInIdeAction" => zoom_step(now, true),
            "ZoomOutIdeAction" => zoom_step(now, false),
            "ResetIdeScaleAction" => 100,
            _ => return false,
        };
        self.set_ide_zoom(to, cx);
        true
    }

    /// Sets the zoom of every window to `percent` and saves it (behaviour 69).
    pub fn set_ide_zoom(&mut self, percent: u16, cx: &mut Context<Self>) {
        let mut s = crate::appearance::ide_settings(cx);
        s.appearance.ide_zoom = percent;
        self.status = Some(match crate::appearance::set_ide_settings(s, cx) {
            Ok(()) => zoom_note(crate::palette::ide_zoom()),
            Err(e) => t!("small-settings-not-saved", why = e.to_string()),
        });
        cx.refresh_windows();
        cx.notify();
    }

    /// Gives the window the zoom of the settings, after the frame being drawn (behaviour 69).
    pub(super) fn follow_ide_zoom(&self, window: &mut Window, cx: &mut Context<Self>) {
        let zoom = f32::from(crate::palette::ide_zoom()) / 100.0;
        if (window.zoom() - zoom).abs() > f32::EPSILON {
            window.defer(cx, move |window, _| window.set_zoom(zoom));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0061 v20 AK-38 (behaviour 69): the steps up and down, the ends, values between
    /// steps, and the status text.
    #[test]
    fn zoom_goes_by_steps() {
        assert_eq!(zoom_step(100, true), 110);
        assert_eq!(zoom_step(110, true), 125);
        assert_eq!(zoom_step(100, false), 90);
        assert_eq!(zoom_step(200, true), 200);
        assert_eq!(zoom_step(50, false), 50);
        assert_eq!(zoom_step(105, true), 110);
        assert_eq!(zoom_step(105, false), 100);
        assert_eq!(zoom_step(40, false), 50);
        assert_eq!(zoom_step(300, true), 200);
        assert_eq!(zoom_note(125), "Zoom 125 %");
        let mut at = 100;
        for _ in 0..20 {
            at = zoom_step(at, true);
        }
        assert_eq!(at, 200);
    }
}
