//! Next and previous area (`SPEC-0275` v30 behaviour 28d): one key goes round the header, the safe
//! mode bar, the side bars, the shown tool windows, the editor and the status bar; a frame shows the
//! area with the keyboard focus and a line in the status bar names it (`SPEC-0061` v26 behaviour 73).

use ferris_idea_i18n::t;
use ferris_idea_ui::tool_windows::{Side, ToolWindow, ViewMode};
use gpui::{App, Context, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use super::{WorkbenchView, c};
use crate::palette::Palette;

/// The action of the next area.
const NEXT_AREA: &str = "FerrisIDEA.NextArea";

/// A part of the window the key stops at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// The main toolbar.
    Header,
    /// The bar with "Trust Project…".
    SafeMode,
    /// The left side bar.
    LeftBar,
    /// The right side bar.
    RightBar,
    /// A shown tool window.
    Panel(ToolWindow),
    /// The editors, or the view over them.
    Editor,
    /// The preview beside the code (SPEC-0394 behaviour 5).
    Preview,
    /// The status bar.
    Status,
}

impl Area {
    /// Its name in the focus line.
    pub fn title(self) -> String {
        match self {
            Area::Header => t!("frame-area-toolbar"),
            Area::SafeMode => t!("frame-area-safe-mode"),
            Area::LeftBar => t!("frame-area-left-bar"),
            Area::RightBar => t!("frame-area-right-bar"),
            Area::Panel(w) => crate::button_names::window_name(w),
            Area::Editor => t!("frame-area-editor"),
            Area::Preview => t!("preview-area"),
            Area::Status => t!("frame-area-status"),
        }
    }
}

/// The focus handles around the areas that are no tool windows.
pub(super) struct AreaFocus([(Area, FocusHandle); 6]);

impl AreaFocus {
    pub(super) fn new(cx: &App) -> Self {
        // The safe mode bar lies inside the editor area: the first that matches counts.
        let areas = [
            Area::SafeMode,
            Area::Header,
            Area::LeftBar,
            Area::RightBar,
            Area::Editor,
            Area::Status,
        ];
        Self(areas.map(|a| (a, cx.focus_handle())))
    }

    fn of(&self, area: Area) -> Option<&FocusHandle> {
        self.0.iter().find(|(a, _)| *a == area).map(|(_, f)| f)
    }
}

/// The 2 px frame in the accent colour over the edge of an area, of an island with its corners.
pub(super) fn frame(island: bool) -> gpui::Div {
    let p = Palette::current();
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .border_2()
        .border_color(c(p.accent))
        .when(island, |d| d.rounded(px(p.island_radius)))
}

impl WorkbenchView {
    /// The areas shown now, in the order of the key.
    pub fn areas(&self, cx: &App) -> Vec<Area> {
        let bars = self.tool_layout.stripes;
        let panels = [Side::Left, Side::Bottom, Side::Right].map(|side| {
            self.shown_tool_windows().into_iter().filter(move |w| {
                self.tool_layout.side(*w) == side
                    && (self.docked_shown(*w) || self.tool_layout.mode(*w) == ViewMode::Undock)
                    && self.tool_window_focus(*w, cx).is_some()
            })
        });
        [
            (Area::Header, true),
            (Area::SafeMode, self.in_safe_mode()),
            (Area::LeftBar, bars),
            (Area::RightBar, bars),
        ]
        .into_iter()
        .filter_map(|(area, shown)| shown.then_some(area))
        .chain(panels.into_iter().flatten().map(Area::Panel))
        .chain([Area::Editor])
        .chain(self.preview_beside(cx).map(|_| Area::Preview))
        .chain([Area::Status])
        .collect()
    }

    /// The area with the keyboard focus; none while a dialog or a popup has it.
    pub fn focused_area(&self, window: &Window, cx: &App) -> Option<Area> {
        if let Some(w) = self.focused_tool_window(window, cx) {
            return Some(Area::Panel(w));
        }
        // It lies inside the editor area.
        if self
            .preview_beside(cx)
            .is_some_and(|f| f.contains_focused(window, cx))
        {
            return Some(Area::Preview);
        }
        let around = self.area_focus.0.iter();
        around
            .filter(|(_, f)| f.contains_focused(window, cx))
            .map(|(area, _)| *area)
            .next()
            .or_else(|| {
                // An editor just opened is not drawn yet; the empty editor area has a focus of
                // its own.
                let rests = self.frame_focus.is_focused(window)
                    || self.resting_focus(cx).is_focused(window);
                rests.then_some(Area::Editor)
            })
    }

    /// The two actions: false while a dialog or a popup has the focus.
    pub(super) fn step_area(
        &mut self,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(from) = self.focused_area(window, cx) else {
            return false;
        };
        let areas = self.areas(cx);
        let n = areas.len();
        let at = areas.iter().position(|a| *a == from).unwrap_or(n - 1);
        self.close_editor_popups();
        match areas[(at + if back { n - 1 } else { 1 }) % n] {
            Area::Panel(w) => {
                if let Some(focus) = self.tool_window_focus(w, cx) {
                    window.focus(&focus, cx);
                }
            }
            Area::Editor => self.focus_editor_area(window, cx),
            Area::Preview => {
                if let Some(focus) = self.preview_beside(cx) {
                    window.focus(&focus, cx);
                }
            }
            area => self.focus_stop(area, |_, _| 0, window, cx),
        }
        cx.notify();
        true
    }

    /// Focuses the button of `area` that `choose` gives from the number of buttons and the
    /// focused one.
    fn focus_stop(
        &self,
        area: Area,
        choose: impl Fn(usize, Option<usize>) -> usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(around) = self.area_focus.of(area) else {
            return;
        };
        let was = window.focused(cx);
        let mut stops: Vec<FocusHandle> = Vec::new();
        window.focus(around, cx);
        loop {
            window.focus_next(cx);
            match window.focused(cx) {
                Some(f) if f != *around && around.contains(&f, window) && !stops.contains(&f) => {
                    stops.push(f);
                }
                _ => break,
            }
        }
        let at = stops.iter().position(|f| Some(f) == was.as_ref());
        let to = stops.get(choose(stops.len(), at)).unwrap_or(around);
        window.focus(to, cx);
    }

    /// Tab and the arrows go round the buttons of an area, Escape leads to the editor. Return and
    /// Space press the focused button, which the toolkit does.
    fn area_key(
        &mut self,
        area: Area,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let k = &event.keystroke;
        let m = &k.modifiers;
        if m.control || m.alt || m.platform || m.shift && k.key != "tab" {
            return;
        }
        let back = match k.key.as_str() {
            "tab" => m.shift,
            "right" | "down" => false,
            "left" | "up" => true,
            "escape" => {
                self.focus_active(window, cx);
                cx.stop_propagation();
                return;
            }
            // The focused button has seen it; no shortcut of the window gets it.
            "enter" | "space" => return cx.stop_propagation(),
            _ => return,
        };
        let step = move |n: usize, at: Option<usize>| match at {
            Some(i) => (i + if back { n - 1 } else { 1 }) % n,
            None => 0,
        };
        self.focus_stop(area, step, window, cx);
        cx.stop_propagation();
        cx.notify();
    }

    /// `el` as an area whose buttons take the keyboard focus by key. A click presses them and
    /// leaves the focus where it is.
    pub(super) fn bar_area(
        &self,
        area: Area,
        el: gpui::Div,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let Some(focus) = self.area_focus.of(area) else {
            return el;
        };
        el.relative()
            .track_focus(focus)
            .capture_any_mouse_down(|_, window, _| window.prevent_default())
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, window, cx| {
                this.area_key(area, e, window, cx);
            }))
            .children(self.area_frame(area, window, cx))
    }

    /// The editor area: what is clicked inside takes the focus itself, the area never does.
    pub(super) fn editor_frame(
        &self,
        el: gpui::AnyElement,
        window: &Window,
        cx: &App,
    ) -> gpui::Div {
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .relative()
            .when_some(self.area_focus.of(Area::Editor), |d, f| d.track_focus(f))
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .child(el)
            .children(self.area_frame(Area::Editor, window, cx))
    }

    /// The frame over the area with the focus.
    pub(super) fn area_frame(&self, area: Area, window: &Window, cx: &App) -> Option<gpui::Div> {
        let island = matches!(area, Area::Panel(_) | Area::Editor);
        (self.focused_area(window, cx) == Some(area)).then(|| frame(island))
    }

    /// "Focus: Commit · Ctrl+Alt+Page Down next area · Escape editor", with the keys in use.
    pub fn focus_line(&self, window: &Window, cx: &App) -> Option<String> {
        if !crate::appearance::ide_settings(cx).appearance.focus_line {
            return None;
        }
        let area = self.focused_area(window, cx)?;
        let mut parts = vec![t!("frame-focus", area = area.title())];
        let key = crate::keymaps::label(NEXT_AREA);
        if !key.is_empty() {
            parts.push(t!("frame-focus-next", key = key));
        }
        match area {
            Area::Editor => {}
            // Escape is the shell's there.
            Area::Panel(ToolWindow::Terminal) => {
                let hide = crate::keymaps::label("HideActiveWindow");
                if !hide.is_empty() {
                    parts.push(t!("frame-focus-hide", key = hide));
                }
            }
            _ => parts.push(t!("frame-focus-escape")),
        }
        Some(parts.join(" · "))
    }

    /// Shows or hides the focus line and saves that.
    pub(super) fn toggle_focus_line(&mut self, cx: &mut Context<Self>) {
        let mut s = crate::appearance::ide_settings(cx);
        s.appearance.focus_line = !s.appearance.focus_line;
        if let Err(e) = crate::appearance::set_ide_settings(s, cx) {
            self.status = Some(t!("small-settings-not-saved", why = e.to_string()));
        }
        cx.refresh_windows();
    }
}
