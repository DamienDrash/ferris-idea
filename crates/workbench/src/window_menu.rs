//! The main menu drawn in the window (`SPEC-0124` v23): Linux and Windows have no menu bar outside
//! the window, so a button at the left end of its header unfolds into the names of the menus. The
//! entries are those of [`crate::menu_bar`], and a chosen item is sent as the same [`IdeAction`].
//!
//! The menu never takes the keyboard focus: while it is open it takes the keys before anything
//! else, so an item acts on the text, tree or terminal that had the focus all the time.

use std::cell::Cell;
use std::rc::Rc;

use ferris_idea_i18n::t;
use gpui::{
    AnyElement, AnyWindowHandle, App, ClickEvent, Context, Entity, FocusHandle, Modifiers,
    MouseButton, Pixels, Point, ScrollHandle, Subscription, Window, anchored, deferred, div, point,
    prelude::*, px,
};

use crate::context_menu::{MenuEntry, MenuItem};
use crate::menu_bar::{BUNDLED_LANGUAGE, BundledLanguage, EXIT, IdeAction, QuitIde, window_menus};
use crate::metrics::{MENU_ITEM_HEIGHT, MENU_PADDING_Y};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, KeyDoes, Role, Semantics};
use crate::tips::{Tipped, declared};
use crate::workbench_view::{c, checks_gutter, menu_step};

/// Whether windows draw the main menu themselves; without it, everywhere but on macOS. Tests set
/// it to have the menu on every system.
pub struct InWindow(pub bool);

impl gpui::Global for InWindow {}

/// Space between the button and what follows it in the header.
pub const BUTTON_GAP: f32 = 8.;
/// Space kept free at the window's edges.
const MARGIN: f32 = 4.;
/// Narrowest menu.
const MIN_WIDTH: f32 = 220.;
/// Height of a line between entries, with its space.
const LINE: f32 = 9.;
/// Height of the arrows over and under a list that is higher than its room.
const MORE: f32 = 16.;
/// What a menu's frame adds to its entries.
const FRAME: f32 = 2. * MENU_PADDING_Y + 2.;

/// The names of these `widths` in lines of at most `room`: the number of names in each.
fn lines(widths: impl Iterator<Item = f32>, room: f32) -> Vec<usize> {
    let mut out = vec![0];
    let mut used = 0.;
    for w in widths {
        if used + w > room && used > 0. {
            out.push(0);
            used = 0.;
        }
        used += w;
        *out.last_mut().expect("one line") += 1;
    }
    out
}

/// Alt pressed and released in the active window with nothing in between, which opens the menu.
/// Every key, press, other modifier or change of the focus or of the active window meanwhile makes
/// it part of something else (Alt+F7, Alt+click, AltGr, Alt+Tab).
#[derive(Debug, Default)]
struct AltTap {
    /// A modifier was down at the last change.
    held: bool,
    armed: bool,
    /// What had the focus when Alt went down.
    focus: Option<FocusHandle>,
}

impl AltTap {
    /// The modifiers are now `m`, in a window that is `active` or not, with `focus`; whether that
    /// ends a tap.
    fn modifiers(&mut self, m: &Modifiers, active: bool, focus: Option<FocusHandle>) -> bool {
        let others = m.control || m.shift || m.platform || m.function;
        let tapped = active && self.armed && !m.alt && !others && self.focus == focus;
        self.armed = active && !self.held && m.alt && !others;
        self.held = m.alt || others;
        self.focus = focus;
        tapped
    }

    /// The window came to the front or left it, with the modifiers `m` down.
    fn activation(&mut self, m: &Modifiers) {
        self.armed = false;
        self.held = m.modified();
    }
}

/// One open menu or submenu.
#[derive(Default)]
struct Level {
    cursor: Option<usize>,
    scroll: ScrollHandle,
    /// Left edge and width as last drawn.
    frame: Rc<Cell<(f32, f32)>>,
    /// Where the pointer was when it opened the list, until it moves or the wheel turns: a press
    /// there was not meant for the entry that appeared under it.
    still: Option<Point<Pixels>>,
}

impl Level {
    /// A list the pointer opened.
    fn pointed(window: &Window) -> Self {
        Self {
            still: Some(window.mouse_position()),
            ..Self::default()
        }
    }

    fn at(cursor: Option<usize>) -> Self {
        Self {
            cursor,
            ..Self::default()
        }
    }
}

/// The unfolded menu names: which one is chosen, and its open menu with the submenus.
struct Open {
    menu: usize,
    levels: Vec<Level>,
}

type Menus = Vec<(&'static str, Vec<MenuEntry>)>;

/// The button with its menus.
pub struct WindowMenu {
    open: Option<Open>,
    alt: AltTap,
    /// The only actions shown, where the window cannot carry out all of them.
    only: Option<&'static [&'static str]>,
    /// Whether a dialog or popup of the window's view is open, asked at the moment of use.
    covers: Box<dyn Fn(&App) -> bool>,
    /// The button's lower edge as last drawn, and the lines the names take: lists start under them.
    edge: Rc<Cell<f32>>,
    /// Marks the button's place in the window: items are sent from there.
    place: FocusHandle,
    window: Option<AnyWindowHandle>,
    _keys: Subscription,
    _activation: Option<Subscription>,
}

/// `entries` without the actions missing in `only`, empty submenus and needless separators.
fn keep(entries: Vec<MenuEntry>, only: &[&str]) -> Vec<MenuEntry> {
    let mut out: Vec<MenuEntry> = Vec::new();
    for e in entries {
        match e {
            MenuEntry::Item(i) if only.contains(&i.action.as_str()) => out.push(MenuEntry::Item(i)),
            MenuEntry::Item(_) => {}
            MenuEntry::Sub(label, sub) => {
                let sub = keep(sub, only);
                if !sub.is_empty() {
                    out.push(MenuEntry::Sub(label, sub));
                }
            }
            MenuEntry::Separator => {
                if !matches!(out.last(), None | Some(MenuEntry::Separator)) {
                    out.push(MenuEntry::Separator);
                }
            }
        }
    }
    if matches!(out.last(), Some(MenuEntry::Separator)) {
        out.pop();
    }
    out
}

/// The entries of the menu `level` levels below the menu's own.
fn entries_at<'a>(menus: &'a Menus, open: &Open, level: usize) -> Option<&'a [MenuEntry]> {
    let mut entries = menus.get(open.menu)?.1.as_slice();
    for l in &open.levels[..level] {
        match entries.get(l.cursor?)? {
            MenuEntry::Sub(_, sub) => entries = sub,
            _ => return None,
        }
    }
    Some(entries)
}

/// `root`, the window's outermost element, opening `menu` with a tap of Alt. F10, the other usual
/// key, belongs to Header/Source in the keymap.
pub(crate) fn with_keys<E: InteractiveElement>(root: E, menu: Option<&Entity<WindowMenu>>) -> E {
    let Some(menu) = menu.cloned() else {
        return root;
    };
    root.on_modifiers_changed(move |e, window, cx| {
        let (active, focus) = (window.is_window_active(), window.focused(cx));
        menu.update(cx, |m, cx| {
            if m.alt.modifiers(&e.modifiers, active, focus) {
                m.toggle(window, cx);
            }
        });
    })
}

impl WindowMenu {
    /// The menu for the window of the view `cx`; `None` where the system draws the menu bar. `only`
    /// limits it to these actions; `covers` says whether a dialog or popup of the view is open.
    pub fn create<V: 'static>(
        only: Option<&'static [&'static str]>,
        covers: impl Fn(&V) -> bool + 'static,
        cx: &mut Context<V>,
    ) -> Option<Entity<Self>> {
        let host = cx.weak_entity();
        let covers = Box::new(move |cx: &App| host.upgrade().is_some_and(|v| covers(v.read(cx))));
        let in_window = cx
            .try_global::<InWindow>()
            .map_or(!cfg!(target_os = "macos"), |i| i.0);
        in_window.then(|| {
            cx.new(|cx: &mut Context<Self>| {
                let this = cx.weak_entity();
                let keys = cx.intercept_keystrokes(move |e, window, cx| {
                    if crate::client_choice::held() {
                        return;
                    }
                    let at = window.window_handle();
                    let taken = this.update(cx, |m, cx| {
                        m.window == Some(at) && m.key(&e.keystroke.key, window, cx)
                    });
                    if taken.unwrap_or_default() {
                        cx.stop_propagation();
                    }
                });
                Self {
                    open: None,
                    alt: AltTap::default(),
                    only,
                    covers,
                    edge: Rc::default(),
                    place: cx.focus_handle(),
                    window: None,
                    _keys: keys,
                    _activation: None,
                }
            })
        })
    }

    /// Whether the menu names are unfolded.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The chosen menu and the labels of the chosen entries below it (tests).
    pub fn chosen(&self, cx: &App) -> Vec<String> {
        let menus = self.menus(cx);
        let Some(open) = &self.open else {
            return Vec::new();
        };
        let mut out = vec![menus[open.menu].0.to_owned()];
        for (n, level) in open.levels.iter().enumerate() {
            let entry = entries_at(&menus, open, n).and_then(|e| e.get(level.cursor?));
            if let Some(MenuEntry::Item(MenuItem { label, .. }) | MenuEntry::Sub(label, _)) = entry
            {
                out.push(label.clone());
            }
        }
        out
    }

    /// Whether a question, dialog or popup of the window is open. The menu then is closed and
    /// neither opens nor runs an item, however it was asked.
    fn covered(&self, window: &Window, cx: &App) -> bool {
        window.has_active_prompt() || (self.covers)(cx)
    }

    fn menus(&self, cx: &App) -> Menus {
        let mut menus = window_menus(cx);
        if let Some(only) = self.only {
            for (_, entries) in &mut menus {
                *entries = keep(std::mem::take(entries), only);
            }
            menus.retain(|(_, entries)| !entries.is_empty());
        }
        menus
    }

    /// A tap of Alt: the menu names with the first one chosen, or closed again.
    fn toggle(&mut self, window: &Window, cx: &mut Context<Self>) {
        match self.open {
            Some(_) => self.close(cx),
            None => self.show(0, Vec::new(), window, cx),
        }
    }

    /// The one way to open the menu.
    fn show(&mut self, menu: usize, levels: Vec<Level>, window: &Window, cx: &mut Context<Self>) {
        self.open = (!self.covered(window, cx)).then_some(Open { menu, levels });
        cx.notify();
    }

    /// Closes the open menu.
    pub(crate) fn close(&mut self, cx: &mut Context<Self>) {
        self.open = None;
        cx.notify();
    }

    /// Closes the menu and sends `action` as the system's menu bar does.
    fn run(&mut self, action: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close(cx);
        let place = self.place.clone();
        let id = action.to_owned();
        let menu = cx.entity();
        window.defer(cx, move |window, cx| {
            if menu.read(cx).covered(window, cx) {
                return;
            }
            if id == EXIT {
                place.dispatch_action(&QuitIde, window, cx);
            } else if id == BUNDLED_LANGUAGE {
                place.dispatch_action(&BundledLanguage, window, cx);
            } else {
                place.dispatch_action(&IdeAction { id }, window, cx);
            }
        });
    }

    /// A key pressed in the window; whether the open menu took it. It takes every key.
    fn key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // The toolkit reports a modifier tapped alone as a key of its own; `with_keys` has the tap.
        if matches!(key, "alt" | "shift" | "control" | "platform" | "function") {
            return false;
        }
        self.alt.armed = false;
        if self.open.is_some() && self.covered(window, cx) {
            self.close(cx);
        }
        let menus = self.menus(cx);
        let Some(open) = self.open.as_mut() else {
            return false;
        };
        let depth = open.levels.len();
        let entries = depth
            .checked_sub(1)
            .and_then(|level| entries_at(&menus, open, level))
            .unwrap_or_default();
        let chosen = open.levels.last().and_then(|l| entries.get(l.cursor?));
        let first = |entries: &[MenuEntry]| Level::at(menu_step(entries, None, true));
        let neighbour = |by: usize| (open.menu + by) % menus.len();
        match key {
            "escape" => {
                if open.levels.pop().is_none() {
                    self.open = None;
                }
            }
            "left" if depth > 1 => {
                open.levels.pop();
            }
            "enter" | "space" | "right" if matches!(chosen, Some(MenuEntry::Sub(..))) => {
                if let Some(MenuEntry::Sub(_, sub)) = chosen {
                    open.levels.push(first(sub));
                }
            }
            "left" | "right" => {
                let to = neighbour(if key == "left" { menus.len() - 1 } else { 1 });
                open.menu = to;
                open.levels = match depth {
                    0 => Vec::new(),
                    _ => vec![first(&menus[to].1)],
                };
            }
            "enter" | "space" | "down" | "up" if depth == 0 => {
                let entries = &menus[open.menu].1;
                open.levels = vec![Level::at(menu_step(entries, None, key != "up"))];
            }
            "enter" | "space" => {
                if let Some(MenuEntry::Item(item)) = chosen
                    && item.enabled
                {
                    let action = item.action.clone();
                    self.run(&action, window, cx);
                }
            }
            "up" | "down" | "home" | "end" => {
                if let Some(level) = open.levels.last_mut() {
                    let from = level.cursor.filter(|_| matches!(key, "up" | "down"));
                    level.cursor = menu_step(entries, from, matches!(key, "down" | "home"));
                }
            }
            _ => {}
        }
        if let Some(level) = self.open.as_ref().and_then(|o| o.levels.last())
            && let Some(i) = level.cursor
        {
            level.scroll.scroll_to_item(i);
        }
        cx.notify();
        true
    }

    /// The pointer moved, to `to`, or the list under it did (`None`).
    fn pointer_left(&mut self, to: Option<Point<Pixels>>) {
        for level in self.open.iter_mut().flat_map(|o| &mut o.levels) {
            level.still = level.still.filter(|at| Some(*at) == to);
        }
    }

    /// Whether the pointer at `at` has not moved since list `level` appeared.
    fn rests(&self, level: usize, at: Point<Pixels>) -> bool {
        let level = self.open.as_ref().and_then(|o| o.levels.get(level));
        level.is_some_and(|l| l.still == Some(at))
    }

    /// The pointer is on entry `i` of menu `level`.
    fn point_at(
        &mut self,
        (level, i): (usize, usize),
        sub: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let Some(at) = open.levels.get(level) else {
            return;
        };
        if at.cursor == Some(i) && (open.levels.len() > level + 1) == sub {
            return;
        }
        open.levels.truncate(level + 1);
        open.levels[level].cursor = Some(i);
        if sub {
            open.levels.push(Level::pointed(window));
        }
        cx.notify();
    }

    fn bar(
        &self,
        open: &Open,
        menus: &Menus,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let m = p.metrics.toolbar.clone();
        let width =
            f32::from(window.viewport_size().width) - crate::window_buttons::width(window, cx);
        // In a narrow window the names take a second line instead of leaving it.
        let room = width - m.button - 5. * MARGIN;
        let widths = menus
            .iter()
            .map(|(n, _)| crate::toolbar_fit::text_width(&crate::menu_texts::group(n)));
        let lines = lines(widths, room);
        let below = (lines.len() - 1) as f32 * m.button;
        let first = |line: usize| lines[..line].iter().sum::<usize>();
        let line_of = |i: usize| (0..lines.len()).rfind(|l| first(*l) <= i).unwrap_or(0);
        let mut names = menus.iter().enumerate().map(|(i, (name, entries))| {
            let shown = crate::menu_texts::group(name);
            let on = open.menu == i;
            let dropped = on && !open.levels.is_empty();
            let list = dropped.then(|| {
                div().absolute().top_0().left_0().child(
                    deferred(
                        anchored()
                            .offset(point(
                                px(0.),
                                px(m.button + below - line_of(i) as f32 * m.button),
                            ))
                            .snap_to_window_with_margin(px(MARGIN))
                            .child(self.list(open, 0, entries, below, window, cx)),
                    )
                    .with_priority(5),
                )
            });
            div()
                .relative()
                .flex_none()
                .child(
                    div()
                        .id(("main-menu", i))
                        .relative()
                        .h(px(m.button))
                        .px_2()
                        .flex()
                        .items_center()
                        .rounded(px(m.radius))
                        .when(on, |d| d.bg(c(p.tree_selection)))
                        .semantics(
                            Semantics::new(Role::MenuItem)
                                .name(shown.clone())
                                .test_id(format!("main-menu-{name}"))
                                .expanded(dropped)
                                .announced(on && open.levels.is_empty())
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .child(shown)
                        .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                            // Past a second line the pointer crosses names on its way into the list:
                            // there a press changes the menu.
                            let Some(open) =
                                this.open.as_ref().filter(|o| o.menu != i && below == 0.)
                            else {
                                return;
                            };
                            if *hovered {
                                let shown = open.levels.iter().take(1);
                                let levels = shown.map(|_| Level::pointed(window)).collect();
                                this.show(i, levels, window, cx);
                            }
                        }))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.show(i, vec![Level::pointed(window)], window, cx);
                        })),
                )
                .children(list)
        });
        div()
            .occlude()
            .relative()
            .flex()
            .flex_col()
            .rounded(px(m.radius))
            .bg(c(p.popup))
            .text_color(c(p.ui_text))
            .semantics(self.keys_said(open, menus))
            .children(lines.iter().map(|n| {
                div()
                    .flex()
                    .children(names.by_ref().take(*n).collect::<Vec<_>>())
            }))
            .into_any_element()
    }

    /// What the keys do while the menu is open (`SPEC-0319` behaviour 56f).
    fn keys_said(&self, open: &Open, menus: &Menus) -> Semantics {
        let last = open.levels.len().checked_sub(1);
        let at = last.and_then(|l| entries_at(menus, open, l)?.get(open.levels[l].cursor?));
        let enter = match at {
            Some(MenuEntry::Item(item)) if item.enabled => effects(&item.action)
                .map_or_else(KeyDoes::Reserved, |e| {
                    e.map_or(KeyDoes::Unknown, KeyDoes::Effects)
                }),
            _ => KeyDoes::Effects(vec![Effect::None]),
        };
        Semantics::new(Role::Menu)
            .name(t!("dialog-name-main-menu"))
            .test_id("main-menu")
            .focused(true)
            .takes(
                &["up", "down", "left", "right", "home", "end", "escape"],
                KeyDoes::Effects(vec![Effect::None]),
            )
            .takes(&["enter", "space"], enter)
    }

    fn list(
        &self,
        open: &Open,
        level: usize,
        entries: &[MenuEntry],
        below: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let at = &open.levels[level];
        let gutter = checks_gutter(entries);
        let frame = at.frame.clone();
        // From under the names to the window's edge; what does not fit is scrolled to.
        let room = f32::from(window.viewport_size().height) - self.edge.get() - below - MARGIN;
        let height: f32 = entries
            .iter()
            .map(|e| match e {
                MenuEntry::Separator => LINE,
                _ => MENU_ITEM_HEIGHT,
            })
            .sum();
        let higher = height + FRAME > room;
        let shown = room - FRAME - 2. * MORE;
        let (scroll, drawn_at) = (at.scroll.clone(), at.scroll.offset().y);
        let hidden = -f32::from(drawn_at);
        let arrows = [(true, hidden > 0.5), (false, hidden + shown < height - 0.5)];
        let [up, down] = arrows.map(|(up, more)| {
            higher.then(|| self.arrow(level, up, more, (height - shown).max(0.), shown / 2., cx))
        });
        let rows = entries.iter().enumerate().map(|(i, e)| {
            let sub = match e {
                MenuEntry::Sub(_, sub) if at.cursor == Some(i) && open.levels.len() > level + 1 => {
                    let (left, width) = at.frame.get();
                    let window_width = f32::from(window.viewport_size().width);
                    let flip =
                        crate::popup_place::submenu_left(left, width, wide(sub), window_width);
                    let (edge, corner) = if flip {
                        (div().left_0(), gpui::Anchor::TopRight)
                    } else {
                        (div().left(gpui::relative(1.)), gpui::Anchor::TopLeft)
                    };
                    // Drawn later than the list, whose scroll area would clip it.
                    Some(
                        edge.absolute().top(px(-6.)).child(
                            deferred(
                                anchored()
                                    .anchor(corner)
                                    .snap_to_window_with_margin(px(MARGIN))
                                    .child(self.list(open, level + 1, sub, below, window, cx)),
                            )
                            .with_priority(6 + level),
                        ),
                    )
                }
                _ => None,
            };
            let last = open.levels.len() == level + 1;
            self.row(e, (level, i), at.cursor == Some(i), last, gutter, cx)
                .children(sub)
        });
        crate::metrics::menu_frame()
            .occlude()
            .relative()
            .bg(c(p.popup))
            .text_color(c(p.ui_text))
            .min_w(px(MIN_WIDTH))
            .semantics(Semantics::new(Role::Menu).test_id(format!("main-menu-level-{level}")))
            .child(
                gpui::canvas(
                    move |b, _, _| frame.set((b.origin.x.into(), b.size.width.into())),
                    // The arrows as the list is after it followed the chosen entry.
                    move |_, _, window, cx| {
                        if scroll.offset().y != drawn_at {
                            window.defer(cx, |window, _| window.refresh());
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(up)
            .child(
                div()
                    .id(("main-menu-list", level))
                    .when(higher, |d| d.h(px(shown)))
                    .overflow_y_scroll()
                    .track_scroll(&at.scroll)
                    .flex()
                    .flex_col()
                    .children(rows),
            )
            .children(down)
            .into_any_element()
    }

    /// The arrow over (`up`) or under a list that is higher than its room, visible while there is
    /// `more` that way; a press scrolls by `step`, at most to `end`.
    fn arrow(
        &self,
        level: usize,
        up: bool,
        more: bool,
        end: f32,
        step: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let way = if up { "up" } else { "down" };
        div()
            .id((if up { "main-menu-up" } else { "main-menu-down" }, level))
            .relative()
            .h(px(MORE))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .when(more, |d| {
                d.child(if up { "▴" } else { "▾" }).semantics(
                    Semantics::new(Role::Button)
                        .name(if up {
                            t!("dialog-name-more-above")
                        } else {
                            t!("dialog-name-more-below")
                        })
                        .test_id(format!("main-menu-more-{way}-{level}"))
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if let Some(at) = this.open.as_ref().and_then(|o| o.levels.get(level)) {
                    let from = -f32::from(at.scroll.offset().y);
                    let to = if up { from - step } else { from + step };
                    let to = to.clamp(0., end);
                    at.scroll.set_offset(point(px(0.), px(-to)));
                }
                cx.notify();
            }))
    }

    fn row(
        &self,
        e: &MenuEntry,
        (level, i): (usize, usize),
        selected: bool,
        last: bool,
        gutter: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = Palette::current();
        let id = gpui::SharedString::from(format!("main-menu-{level}-{i}"));
        let (label, item) = match e {
            MenuEntry::Separator => {
                return div()
                    .id(id)
                    .flex_none()
                    .h(px(1.))
                    .my(px(4.))
                    .mx(px(8.))
                    .bg(c(p.separator));
            }
            MenuEntry::Item(item) => (&item.label, Some(item)),
            MenuEntry::Sub(label, _) => (label, None),
        };
        let enabled = item.is_none_or(|i| i.enabled);
        let checked = item.is_some_and(|i| i.checked);
        let action = item.map(|i| i.action.clone());
        let shortcut = action.as_ref().map(|a| {
            crate::context_menu::shortcut_label(a, &crate::keymaps::current(), crate::tips::macos())
        });
        let mut said = Semantics::new(Role::MenuItem)
            .name(label.clone())
            .test_id(format!("menu-{label}"))
            .enabled(enabled)
            .announced(selected && last)
            .action(AxAction::Click);
        if gutter && item.is_some() {
            said = said.checked(checked);
        }
        if let Some(keys) = shortcut.as_ref().filter(|s| !s.is_empty()) {
            said = said.keyboard_shortcut(keys.clone());
        }
        said = match action.as_deref().map(effects) {
            None => said.expanded(selected && !last).effects(&[Effect::None]),
            Some(Ok(Some(effects))) => said.effects(&effects),
            Some(Ok(None)) => said,
            Some(Err(reserved)) => said.reserved(reserved),
        };
        crate::metrics::menu_item(id, selected && enabled)
            .relative()
            .flex_none()
            .whitespace_nowrap()
            .gap_4()
            .semantics(said)
            .when(!enabled, |d| d.text_color(c(p.ui_dim)))
            .when(gutter, |d| {
                d.child(
                    div()
                        .w(px(12.))
                        .flex_none()
                        .child(if checked { "✓" } else { "" }),
                )
            })
            .child(div().flex_1().child(label.clone()))
            .children(shortcut.map(|s| div().text_color(c(p.ui_dim)).child(s)))
            .when(action.is_none(), |d| {
                d.child(crate::icon_images::icon("general/chevronRight"))
            })
            // Not `on_hover`: that also tells of a list that appeared under a resting pointer.
            .on_mouse_move(cx.listener({
                let sub = action.is_none();
                move |this, e: &gpui::MouseMoveEvent, window, cx| {
                    if !this.rests(level, e.position) {
                        this.point_at((level, i), sub, window, cx);
                    }
                }
            }))
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if this.rests(level, e.position()) {
                    return;
                }
                match &action {
                    Some(action) if enabled => this.run(action, window, cx),
                    Some(_) => {}
                    None => this.point_at((level, i), true, window, cx),
                }
            }))
    }
}

/// The effects of an item for the UI driver (`SPEC-0319` behaviour 35), or why it is the person's.
fn effects(action: &str) -> Result<Option<Vec<Effect>>, crate::semantics::Reserved> {
    use ferris_idea_uidriver::security::{effects_of_action, reserved_action};
    match reserved_action(action) {
        Some(reserved) => Err(reserved),
        None => Ok(effects_of_action(action)),
    }
}

/// About how wide a menu with `entries` is drawn.
fn wide(entries: &[MenuEntry]) -> f32 {
    let keymap = crate::keymaps::current();
    entries
        .iter()
        .map(|e| match e {
            MenuEntry::Item(i) => {
                let keys =
                    crate::context_menu::shortcut_label(&i.action, &keymap, crate::tips::macos());
                crate::toolbar_fit::text_width(&i.label) + crate::toolbar_fit::text_width(&keys)
            }
            MenuEntry::Sub(label, _) => crate::toolbar_fit::text_width(label) + 32.,
            MenuEntry::Separator => 0.,
        })
        .fold(MIN_WIDTH, f32::max)
}

impl Render for WindowMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.window = Some(window.window_handle());
        if self.open.is_some() && self.covered(window, cx) {
            self.open = None;
        }
        if self._activation.is_none() {
            // Alt+Tab and a click into another program close the menu and are no tap of Alt.
            self._activation = Some(cx.observe_window_activation(window, |this, window, cx| {
                this.alt.activation(&window.modifiers());
                this.close(cx);
            }));
        }
        let p = Palette::current();
        let m = p.metrics.toolbar.clone();
        let this = cx.weak_entity();
        let edge = self.edge.clone();
        // Alt with a press or the wheel is a gesture of what lies under the pointer.
        let presses = gpui::canvas(
            move |b: gpui::Bounds<Pixels>, _, _| edge.set(b.origin.y.into()),
            move |_, _, window, _| {
                let on_press = this.clone();
                let on_move = this.clone();
                window.on_mouse_event(move |e: &gpui::MouseMoveEvent, _, _, cx| {
                    let _ = on_move.update(cx, |m, _| m.pointer_left(Some(e.position)));
                });
                window.on_mouse_event(move |_: &gpui::MouseDownEvent, _, _, cx| {
                    let _ = on_press.update(cx, |m, _| m.alt.armed = false);
                });
                window.on_mouse_event(move |_: &gpui::ScrollEvent, _, _, cx| {
                    let _ = this.update(cx, |m, _| {
                        m.alt.armed = false;
                        m.pointer_left(None);
                    });
                });
            },
        )
        .absolute()
        .top(px(m.button))
        .size_0();
        let unfolded = self.open.as_ref().map(|open| {
            let menus = self.menus(cx);
            let size = window.viewport_size();
            // A press anywhere else closes the menu and goes no further.
            let backdrop = deferred(
                anchored().position(point(px(0.), px(0.))).child(
                    div()
                        .id("main-menu-backdrop")
                        .w(size.width)
                        .h(size.height)
                        .occlude()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.close(cx)),
                        )
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(|this, _, _, cx| this.close(cx)),
                        ),
                ),
            )
            .with_priority(3);
            let bar = deferred(
                anchored()
                    .offset(point(px(m.button + MARGIN), px(0.)))
                    .child(self.bar(open, &menus, window, cx)),
            )
            .with_priority(4);
            div().absolute().top_0().left_0().child(backdrop).child(bar)
        });
        let line = || div().w(px(14.)).h(px(1.5)).bg(c(p.ui_text));
        div()
            .relative()
            .flex_none()
            .child(presses)
            .child(
                div()
                    .id("main-menu-button")
                    .relative()
                    .track_focus(&self.place)
                    // A press leaves the focus where it is.
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .size(px(m.button))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(3.))
                    .rounded(px(m.radius))
                    .hover(|s| s.bg(c(p.toolbar_hover)))
                    .when(self.is_open(), |d| d.bg(c(p.toolbar_hover)))
                    .children(crate::title_bar::control())
                    .tip(declared!(MAIN_TOOLBAR, "main-menu-button"))
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(t!("tip-main-menu-button"))
                            .test_id("main-menu-button")
                            .expanded(self.is_open())
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child(line())
                    .child(line())
                    .child(line())
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.show(0, vec![Level::pointed(window)], window, cx);
                    })),
            )
            .children(unfolded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(alt: bool, control: bool) -> Modifiers {
        Modifiers {
            alt,
            control,
            ..Modifiers::default()
        }
    }

    #[test]
    fn only_alt_alone_is_a_tap() {
        let mut tap = AltTap::default();
        assert!(!tap.modifiers(&held(true, false), true, None));
        assert!(tap.modifiers(&held(false, false), true, None));
        assert!(!tap.modifiers(&held(false, false), true, None));
        // AltGr is Control and Alt on Windows, released one after the other.
        for m in [(false, true), (true, true), (true, false), (false, false)] {
            assert!(!tap.modifiers(&held(m.0, m.1), true, None), "{m:?}");
        }
        // Alt first, then Control.
        for m in [(true, false), (true, true), (true, false), (false, false)] {
            assert!(!tap.modifiers(&held(m.0, m.1), true, None), "{m:?}");
        }
        // A key or a press in between.
        tap.modifiers(&held(true, false), true, None);
        tap.armed = false;
        assert!(!tap.modifiers(&held(false, false), true, None));
        // Pressed or released while the window was not active, or activated in between.
        for (down, up) in [(false, true), (true, false)] {
            tap.modifiers(&held(true, false), down, None);
            assert!(!tap.modifiers(&held(false, false), up, None));
        }
        tap.modifiers(&held(true, false), true, None);
        tap.activation(&held(true, false));
        assert!(!tap.modifiers(&held(true, false), true, None));
        assert!(!tap.modifiers(&held(false, false), true, None));
    }

    #[test]
    fn names_stay_in_their_lines() {
        let widths = || [50., 50., 60., 40.].into_iter();
        assert_eq!(lines(widths(), 200.), [4]);
        assert_eq!(lines(widths(), 110.), [2, 2]);
        assert_eq!(lines(widths(), 30.), [1, 1, 1, 1]);
    }

    #[test]
    fn a_limited_menu_has_no_loose_ends() {
        let item = |id: &str| {
            MenuEntry::Item(MenuItem {
                label: id.into(),
                action: id.into(),
                enabled: true,
                checked: false,
            })
        };
        let line = || MenuEntry::Separator;
        let sub = |e| MenuEntry::Sub("S".into(), e);
        let all = vec![
            item("x"),
            line(),
            item("a"),
            line(),
            sub(vec![item("x")]),
            line(),
            sub(vec![item("b"), line(), item("x")]),
            line(),
            item("x"),
        ];
        assert_eq!(
            keep(all, &["a", "b"]),
            [item("a"), line(), sub(vec![item("b")])]
        );
    }
}
