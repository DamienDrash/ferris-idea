//! The window's own buttons (`SPEC-0061` v21 behaviour 70): Windows draws no title bar over a
//! window whose toolbar takes its place, and a Wayland desktop without server-side decorations
//! (GNOME) draws none at all. There the window draws Minimize, Maximize and Close itself and says
//! which part of its header moves it. macOS and a desktop that decorates windows are unchanged.
//!
//! On Windows the areas are named to the system, which moves the window, maximises it on a double
//! click, opens its menu on a right click and offers the snap layouts over Maximize. Elsewhere
//! the same is asked of the toolkit.

use ferris_idea_i18n::t;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Decorations, HitboxBehavior, Hsla, MouseButton, PathBuilder,
    Window, WindowControlArea, WindowId, deferred, div, point, prelude::*, px, rgb,
};

use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// Who misses the title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// Windows, where our toolbar replaces it; other windows of ours keep the system's.
    Toolbar,
    /// A desktop that decorates no window.
    Everywhere,
}

/// Tests draw the buttons on any system with it.
pub struct DrawnButtons(pub Missing);

impl gpui::Global for DrawnButtons {}

/// Width of one button, as Windows draws them.
const BUTTON: f32 = 46.;
/// Height of the strip in windows without a toolbar, as a title bar of Windows.
const STRIP: f32 = 32.;
/// Side of the drawn signs.
const SIGN: f32 = 10.;
/// Close under the pointer, as in Windows on every theme.
const CLOSE_HOVER: u32 = 0xc42b1c;

fn missing(window: &Window, cx: &App) -> Option<Missing> {
    if window.is_fullscreen() {
        return None;
    }
    if let Some(drawn) = cx.try_global::<DrawnButtons>() {
        return Some(drawn.0);
    }
    if cfg!(target_os = "windows") {
        return Some(Missing::Toolbar);
    }
    (cfg!(target_os = "linux") && matches!(window.window_decorations(), Decorations::Client { .. }))
        .then_some(Missing::Everywhere)
}

type ShouldClose = Rc<dyn Fn(&mut Window, &mut App) -> bool>;

thread_local! {
    /// What each window asks before it closes.
    static ASKS: RefCell<HashMap<WindowId, ShouldClose>> = RefCell::new(HashMap::new());
}

/// Registers what `window` asks before it closes, for the system (its close button, Alt+F4) and
/// for the button drawn here alike.
pub fn on_should_close(
    window: &mut Window,
    cx: &App,
    ask: impl Fn(&mut Window, &mut App) -> bool + 'static,
) {
    let id = window.window_handle().window_id();
    let ask: ShouldClose = Rc::new(move |window, cx| {
        let closes = ask(window, cx);
        if closes {
            ASKS.with_borrow_mut(|a| a.remove(&id));
        }
        closes
    });
    ASKS.with_borrow_mut(|a| a.insert(id, ask.clone()));
    window.on_window_should_close(cx, move |window, cx| ask(window, cx));
}

/// A window whose `on_window_should_close` is [`on_should_close`].
pub struct Asking<'a>(pub &'a mut Window);

impl std::ops::Deref for Asking<'_> {
    type Target = Window;

    fn deref(&self) -> &Window {
        self.0
    }
}

impl std::ops::DerefMut for Asking<'_> {
    fn deref_mut(&mut self) -> &mut Window {
        self.0
    }
}

impl Asking<'_> {
    /// See [`on_should_close`].
    pub fn on_window_should_close(
        &mut self,
        cx: &App,
        ask: impl Fn(&mut Window, &mut App) -> bool + 'static,
    ) {
        on_should_close(self.0, cx, ask);
    }
}

/// Closes `window` as Alt+F4 does.
fn close(window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let ask = ASKS.with_borrow(|a| a.get(&id).cloned());
    if ask.is_none_or(|ask| ask(window, cx)) {
        window.remove_window();
    }
}

/// The width the buttons take from the window's header.
pub fn width(window: &Window, cx: &App) -> f32 {
    missing(window, cx).map_or(0., |_| {
        let can = window.window_controls();
        BUTTON * (1. + f32::from(u8::from(can.minimize)) + f32::from(u8::from(can.maximize)))
    })
}

/// `free`, an empty part of the header, moves the window.
pub fn drag_area(free: gpui::Div, window: &Window, cx: &App) -> AnyElement {
    match missing(window, cx) {
        None => free.into_any_element(),
        Some(Missing::Toolbar) => free
            .h_full()
            .min_w(px(24.))
            .window_control_area(WindowControlArea::Drag)
            .into_any_element(),
        Some(Missing::Everywhere) => free
            .h_full()
            .min_w(px(24.))
            .on_mouse_down(MouseButton::Left, |e, window, _| match e.click_count {
                2 => window.zoom_window(),
                _ => window.start_window_move(),
            })
            .on_mouse_down(MouseButton::Right, |e, window, _| {
                window.show_window_menu(e.position)
            })
            .into_any_element(),
    }
}

/// `toolbar` with the buttons at its right; it never reaches under them.
pub fn beside(toolbar: AnyElement, height: f32, window: &Window, cx: &App) -> AnyElement {
    if missing(window, cx).is_none() {
        return toolbar;
    }
    div()
        .flex()
        .flex_none()
        .w_full()
        .h(px(height))
        .child(div().flex_1().min_w_0().overflow_hidden().child(toolbar))
        .child(buttons(height, window, cx))
        .into_any_element()
}

/// `root`, a window without a toolbar, with a title bar of our own where nobody draws one.
pub fn with_title_bar<E: Styled + ParentElement>(
    root: E,
    title: &str,
    window: &Window,
    cx: &App,
) -> E {
    if missing(window, cx) != Some(Missing::Everywhere) {
        return root;
    }
    let p = Palette::current();
    let bar = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(STRIP))
        .flex()
        .bg(c(p.window))
        .text_color(c(p.ui_text))
        .text_size(px(13.))
        .child(drag_area(
            div()
                .flex_1()
                .min_w_0()
                .px_3()
                .flex()
                .items_center()
                .truncate()
                .child(title.to_owned()),
            window,
            cx,
        ))
        .child(buttons(STRIP, window, cx));
    root.pt(px(STRIP)).child(deferred(bar))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl Button {
    fn name(self) -> &'static str {
        match self {
            Self::Minimize => "Minimize", // not-shown: element and test id
            Self::Maximize => "Maximize", // not-shown: element and test id
            Self::Restore => "Restore",   // not-shown: element and test id
            Self::Close => "Close",       // not-shown: element and test id
        }
    }

    fn shown(self) -> String {
        match self {
            Self::Minimize => t!("e4-window-minimize"),
            Self::Maximize => t!("e4-window-maximize"),
            Self::Restore => t!("e4-window-restore"),
            Self::Close => t!("e4-window-close"),
        }
    }

    fn area(self) -> WindowControlArea {
        match self {
            Self::Minimize => WindowControlArea::Min,
            Self::Maximize | Self::Restore => WindowControlArea::Max,
            Self::Close => WindowControlArea::Close,
        }
    }

    fn press(self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Minimize => window.minimize_window(),
            Self::Maximize | Self::Restore => window.zoom_window(),
            Self::Close => close(window, cx),
        }
    }
}

/// The buttons in the order of Windows. They are drawn over a dialog of the window, as a title
/// bar would be, and under menus and popups.
fn buttons(height: f32, window: &Window, cx: &App) -> AnyElement {
    let can = window.window_controls();
    let larger = if window.is_maximized() {
        Button::Restore
    } else {
        Button::Maximize
    };
    let shown = [
        can.minimize.then_some(Button::Minimize),
        can.maximize.then_some(larger),
        Some(Button::Close),
    ];
    div()
        .flex_none()
        .w(px(width(window, cx)))
        .h(px(height))
        .child(deferred(div().flex().h(px(height)).children(
            shown.into_iter().flatten().map(|b| button(b, height)),
        )))
        .into_any_element()
}

fn button(b: Button, height: f32) -> impl IntoElement {
    let p = Palette::current();
    let name = b.name();
    let shown = b.shown();
    let hover: Hsla = match b {
        Button::Close => rgb(CLOSE_HOVER).into(),
        _ => c(p.toolbar_hover),
    };
    div()
        .id(name)
        .relative()
        .occlude()
        .w(px(BUTTON))
        .h(px(height))
        .hover(move |s| s.bg(hover))
        .window_control_area(b.area())
        .semantics(
            Semantics::new(Role::Button)
                .name(shown)
                .test_id(format!("window-{}", name.to_lowercase()))
                .action(AxAction::Click)
                .effects(&[Effect::None]),
        )
        // A press leaves the focus where it is.
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        // On Windows the system carries out a real click on the area named above; a click a
        // program or a screen reader makes does not reach it.
        .on_click(move |_: &ClickEvent, window, cx| {
            if !cfg!(target_os = "windows") || crate::semantics::is_made_here() {
                cx.stop_propagation();
                b.press(window, cx);
            }
        })
        .child(sign(b, c(p.ui_text)))
}

/// The sign of `b`, drawn as thin lines; white on the red of Close.
fn sign(b: Button, color: Hsla) -> impl IntoElement {
    gpui::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            let color = match b {
                Button::Close if hitbox.is_hovered(window) => gpui::white(),
                _ => color,
            };
            let middle = bounds.center();
            let half = SIGN / 2.;
            let mut line = |points: &[(f32, f32)]| {
                let mut path = PathBuilder::stroke(px(1.));
                for (i, (x, y)) in points.iter().enumerate() {
                    let at = point(middle.x + px(*x), middle.y + px(*y));
                    match i {
                        0 => path.move_to(at),
                        _ => path.line_to(at),
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            };
            let mut square = |l: f32, t: f32, r: f32, b: f32| {
                line(&[(l, t), (r, t), (r, b), (l, b), (l, t)]);
            };
            match b {
                Button::Minimize => line(&[(-half, 0.), (half, 0.)]),
                Button::Maximize => square(-half, -half, half, half),
                Button::Restore => {
                    square(-half, -half + 2., half - 2., half);
                    line(&[
                        (-half + 2., -half + 2.),
                        (-half + 2., -half),
                        (half, -half),
                        (half, half - 2.),
                        (half - 2., half - 2.),
                    ]);
                }
                Button::Close => {
                    line(&[(-half, -half), (half, half)]);
                    line(&[(-half, half), (half, -half)]);
                }
            }
        },
    )
    .absolute()
    .size_full()
}
