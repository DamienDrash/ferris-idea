//! The one button of the top bar for Code, Split and Preview, its menu, and switching previews off
//! (`SPEC-0394` behaviours 28 and 29). Its place stays free for a file without a preview, and it is
//! as wide as its longest word, so nothing beside it ever moves.

use ferris_idea_core::PreviewView;
use ferris_idea_i18n::t;
use ferris_idea_preview::kind::PreviewKind;
use gpui::{AnyElement, App, Context, KeyDownEvent, Window, div, prelude::*, px};

use super::preview::VIEWS;
use super::{WorkbenchView, c, widget_chevron};
use crate::menu_button::MenuButton as _;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::status_note_model::StatusAnswer;
use crate::tips::{Tipped, declared};

/// Switches previews off and on again; the answer in the status bar offers the second.
const OFF: &str = "FerrisIDEA.PreviewsOff";
const ON: &str = "FerrisIDEA.PreviewsOn";
/// The row Turn Off Previews, after those of the views.
const OFF_ROW: usize = VIEWS.len();
/// Space beside and between icon and word, and what the chevron takes.
const SPACE: [f32; 2] = [6., 5.];
const CHEVRON: f32 = 16.;

/// Whether files have previews: the setting **Preview beside the code**.
pub(super) fn previews_on(cx: &App) -> bool {
    cx.try_global::<crate::appearance::CurrentIdeSettings>()
        .is_none_or(|s| s.0.preview.enabled)
}

/// What the window does not offer while previews are off.
pub(crate) fn hidden_actions(cx: &App) -> Vec<&'static str> {
    match previews_on(cx) {
        true => Vec::new(),
        false => VIEWS.iter().map(|(id, _)| *id).collect(),
    }
}

/// The word of a view, its line in the menu, and its pictogram on 16 and on 20 points.
fn words(view: PreviewView) -> (String, String, [&'static str; 2]) {
    match view {
        PreviewView::Code => (
            t!("show-as-code"),
            t!("show-as-code-line"),
            ["ferris-idea/viewCode", "ferris-idea/viewCode@20x20"],
        ),
        PreviewView::Split => (
            t!("show-as-split"),
            t!("show-as-split-line"),
            ["ferris-idea/viewSplit", "ferris-idea/viewSplit@20x20"],
        ),
        PreviewView::Preview => (
            t!("show-as-preview"),
            t!("show-as-preview-line"),
            ["ferris-idea/viewPreview", "ferris-idea/viewPreview@20x20"],
        ),
    }
}

/// The width of the longest word.
pub(super) fn longest_word(measure: impl Fn(&str) -> f32) -> f32 {
    let widths = VIEWS.iter().map(|(_, view)| measure(&words(*view).0));
    widths.fold(0., f32::max).ceil()
}

/// The width of the button without a word, and what a word adds to its own width.
pub(super) fn button_width() -> [f32; 2] {
    let m = &Palette::current().metrics.toolbar;
    [2. * SPACE[0] + m.icon + CHEVRON, SPACE[1]]
}

impl WorkbenchView {
    /// How the file in front is shown, and whether it is a picture, which has only the preview.
    pub fn shown_as(&self, cx: &App) -> Option<(PreviewView, bool)> {
        let path = self.active_path().filter(|_| !self.editors_covered())?;
        let view = self.preview_view(&path, cx)?;
        Some((view, PreviewKind::of(&path) == Some(PreviewKind::Picture)))
    }

    /// The button and its open menu; `word` is the room of the longest word, when words are shown.
    pub(super) fn show_as_button(
        &self,
        word: Option<f32>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !previews_on(cx) {
            return None;
        }
        let p = Palette::current();
        let m = p.metrics.toolbar.clone();
        let [bare, beside] = button_width();
        let width = px(bare + word.map_or(0., |w| w + beside));
        let Some((view, _)) = self.shown_as(cx) else {
            let free = div().flex_none().w(width);
            return Some(crate::window_buttons::drag_area(free, window, cx));
        };
        let open = self.previews.menu.is_some();
        let (name, _, [small, large]) = words(view);
        let icon = if m.icon > 16. { large } else { small };
        let said = t!("show-as-name", view = name.as_str());
        let tip = said.clone();
        let button = div()
            .id("show-as")
            .map(crate::welcome_view::stop)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(SPACE[1]))
            .px(px(SPACE[0]))
            .w(width)
            .h(px(m.button))
            .rounded(px(m.radius))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .when(open, |d| d.bg(c(p.toolbar_hover)))
            .children(crate::title_bar::control())
            .when(!open, |d| {
                d.tip_with("show-as", move || {
                    let mut now = crate::tips::of(declared!(MAIN_TOOLBAR, "show-as"));
                    now.title = tip.clone();
                    now
                })
            })
            .child(crate::icon_images::icon_sized(icon, m.icon))
            .when_some(word, |d, room| {
                d.child(div().w(px(room)).whitespace_nowrap().child(name))
            })
            .child(widget_chevron())
            .semantics(
                Semantics::new(Role::Button)
                    .name(said)
                    .test_id("show-as")
                    .expanded(open)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_menu_click(
                open,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_show_as(cx);
                }),
            );
        let menu = self.previews.menu.map(|at| {
            let menu = self.show_as_menu(at, window, cx);
            crate::metrics::under_button(false, menu)
        });
        Some(
            div()
                .relative()
                .flex_none()
                .child(button)
                .children(menu)
                .into_any_element(),
        )
    }

    /// Opens the menu of the button, with the present view chosen, or closes it.
    pub fn toggle_show_as(&mut self, cx: &mut Context<Self>) {
        let now = self.shown_as(cx).map(|(view, _)| view);
        let at = VIEWS.iter().position(|(_, view)| Some(*view) == now);
        self.previews.menu = match self.previews.menu {
            Some(_) => None,
            None => at,
        };
        self.run_more_menu = false;
        self.settings_menu = false;
        cx.notify();
    }

    fn show_as_menu(&self, at: usize, window: &Window, cx: &mut Context<Self>) -> gpui::Div {
        let p = Palette::current();
        let path = self.active_path().unwrap_or_default();
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let (now, picture) = self.shown_as(cx).unwrap_or_default();
        let keymap = crate::keymaps::current();
        let row = |i: usize, id: &'static str, icon: Option<&'static str>, words: [String; 2]| {
            let [name, line] = words;
            let view = VIEWS.get(i).map(|(_, view)| *view);
            let off = picture && view.is_some_and(|v| v != PreviewView::Preview);
            let key = view.map(|_| {
                crate::context_menu::shortcut_label(VIEWS[i].0, &keymap, crate::tips::macos())
            });
            let mut said = Semantics::new(Role::MenuItem)
                .name(name.clone())
                .description(line.clone())
                .test_id(id)
                .enabled(!off)
                .selected(at == i)
                .announced(at == i)
                .action(AxAction::Click)
                .effects(&[Effect::None]);
            if view.is_some() {
                said = said.checked(view == Some(now));
            }
            if let Some(key) = key.clone().filter(|k| !k.is_empty()) {
                said = said.keyboard_shortcut(key);
            }
            let ticked = view == Some(now);
            crate::metrics::menu_item(id, at == i)
                .relative()
                .py(px(4.))
                .gap(px(8.))
                .semantics(said)
                .child(div().w(px(16.)).flex_none().when(ticked, |d| d.child("✓")))
                .child(
                    div()
                        .size(px(20.))
                        .flex_none()
                        .children(icon.map(|i| crate::icon_images::icon_sized(i, 20.))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .when(ticked, |d| d.font_weight(gpui::FontWeight::SEMIBOLD))
                                .when(off, |d| d.text_color(c(p.ui_dim)))
                                .child(name),
                        )
                        .child(div().text_color(c(p.ui_muted)).child(line)),
                )
                .children(key.map(|key| {
                    div()
                        .flex_none()
                        .pl_4()
                        .text_color(c(p.ui_muted))
                        .child(key)
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.choose_show_as(i, window, cx);
                    // The mouse has no way back to the code of its own.
                    if this.previews.menu.is_none() {
                        this.focus_active(window, cx);
                    }
                }))
        };
        let views = VIEWS.iter().enumerate().map(|(i, (_, view))| {
            let (name, line, [_, icon]) = words(*view);
            let off = picture && *view != PreviewView::Preview;
            let line = if off {
                t!("preview-only-picture")
            } else {
                line
            };
            let id = ["show-as-code", "show-as-split", "show-as-preview"][i];
            row(i, id, Some(icon), [name, line])
        });
        let views: Vec<_> = views.collect();
        let off = [t!("show-as-off"), t!("show-as-off-line")];
        let off = row(OFF_ROW, "show-as-off", None, off);
        let room = f32::from(window.viewport_size().width) - 16.;
        crate::metrics::menu_frame()
            .occlude()
            .relative()
            .w(px(room.min(400.)))
            .bg(c(p.popup))
            .flex()
            .flex_col()
            .semantics(
                Semantics::new(Role::Menu)
                    .name(t!("show-as-title", file = file.as_ref()))
                    .test_id("show-as-menu"),
            )
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.previews.menu = None;
                cx.notify();
            }))
            .child(
                div()
                    .px(px(16.))
                    .py(px(2.))
                    .text_color(c(p.ui_muted))
                    .child(t!("show-as-title", file = file.as_ref())),
            )
            .children(views)
            .child(div().my_1().mx(px(8.)).h(px(1.)).bg(c(p.popup_border)))
            .child(off)
    }

    /// A key while the menu is open, before the button that has the focus gets it: the arrows, Home and
    /// End move, Return and Space choose, Escape closes. Every other key closes it and goes on.
    pub(super) fn show_as_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.previews.menu else {
            return;
        };
        let k = &event.keystroke;
        let rows = OFF_ROW + 1;
        let to = match k.key.as_str() {
            _ if k.modifiers.modified() => None,
            "down" => Some((at + 1) % rows),
            "up" => Some((at + rows - 1) % rows),
            "home" => Some(0),
            "end" => Some(OFF_ROW),
            _ => None,
        };
        self.previews.menu = to;
        cx.notify();
        match k.key.as_str() {
            _ if to.is_some() => cx.stop_propagation(),
            "escape" => cx.stop_propagation(),
            "enter" | "space" => {
                cx.stop_propagation();
                // The toolkit presses the focused button when the key goes up.
                self.more_key_held = true;
                self.choose_show_as(at, window, cx);
            }
            _ => {}
        }
    }

    /// Chooses a row; one that is marked as not possible does nothing, and the menu stays.
    fn choose_show_as(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let picture = self.shown_as(cx).is_some_and(|(_, picture)| picture);
        let view = VIEWS.get(row).map(|(_, view)| *view);
        if picture && view.is_some_and(|v| v != PreviewView::Preview) {
            self.previews.menu = Some(row);
            return cx.notify();
        }
        self.previews.menu = None;
        match VIEWS.get(row) {
            Some((_, view)) => self.set_preview_view(*view, window, cx),
            None => self.set_previews(false, window, cx),
        }
        cx.notify();
    }

    /// Switches previews on or off in every window; what was chosen for each kind of file is kept.
    pub fn set_previews(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut settings = crate::appearance::ide_settings(cx);
        settings.preview.enabled = on;
        let kept = crate::appearance::set_ide_settings(settings, cx);
        self.sync_previews(window, cx);
        // The button that had the keyboard is gone, or the preview is.
        self.focus_active(window, cx);
        let answer = match kept {
            Err(e) => StatusAnswer::failure(t!("preview-not-kept", why = e.to_string())),
            Ok(()) if on => StatusAnswer::outcome(t!("previews-back")),
            Ok(()) => {
                StatusAnswer::outcome(t!("previews-off")).with_button(t!("previews-undo"), ON)
            }
        };
        self.set_answer(answer, cx);
        cx.notify();
    }

    /// The two actions behind the menu and its Undo; false for another id.
    pub(super) fn run_previews_switch(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if id != ON && id != OFF {
            return false;
        }
        self.set_previews(id == ON, window, cx);
        true
    }
}
