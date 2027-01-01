//! The keys of the header's + and ⋯ and of the chat's Attach list (`SPEC-0363` v1.12 behaviours 3,
//! 4, 69): each button is a stop of Tab; Return, Space or ↓ opens its list with the focus on the
//! first item, ↑, ↓, Tab and ⇧Tab move, Return or Space chooses, Escape closes and goes back to the
//! button. A choice by key or by click leaves the focus in the message field, or in what it opened.
//! The session switcher is opened the same way and has keys of its own (`popup_key`); the dialogs
//! have these, but no button of theirs gets the focus by itself (v1.14).

use ferris_idea_i18n::Protected;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ferris_idea_core::ai_sessions::Kind;
use gpui::{
    ClickEvent, Context, Div, FocusHandle, KeyDownEvent, ScrollAnchor, ScrollHandle, Stateful,
    Window, prelude::*,
};

use super::sessions::{CLAUDE_START, Popup};
use super::{AiChatView, not_ready};
use crate::palette::Palette;
use crate::semantics::{self, Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::workbench_view::c;

/// What an item does.
type Act = Rc<dyn Fn(&mut AiChatView, &mut Window, &mut Context<AiChatView>)>;

/// An item of the open list as it was drawn.
struct Item {
    focus: FocusHandle,
    anchor: ScrollAnchor,
    /// It starts a program or is the person's decision: no key a program sent presses it.
    person: bool,
    act: Act,
}

/// Which button and its list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    New,
    More,
    Attach,
    Switcher,
    /// Find agents, Continue, Run once or Start in a confined terminal.
    Dialog,
}

/// The stops of the header's buttons, the Attach button and the open list.
pub(super) struct MenuKeys {
    pub(super) new: FocusHandle,
    pub(super) more: FocusHandle,
    pub(super) attach: FocusHandle,
    pub(super) switcher: FocusHandle,
    /// **Show** at the refusal of one more plan session.
    running: FocusHandle,
    /// The button of a chat that cannot answer yet, such as Sign in.
    pub(super) fix: FocusHandle,
    /// Kept per item id, so an item added while the list is open does not move the focus.
    handles: RefCell<HashMap<String, FocusHandle>>,
    items: RefCell<Vec<Item>>,
    pub(super) scroll: ScrollHandle,
    /// The list was opened by key: its first item gets the focus once it is drawn.
    pub(super) first: bool,
    /// The last item was chosen by key.
    by_key: bool,
}

/// An item of a list before it says what it does.
pub(super) struct MenuRow<'a> {
    pub(super) view: &'a AiChatView,
    pub(super) id: String,
    pub(super) row: Stateful<Div>,
    /// It starts a program or is the person's decision: no key a program sent presses it.
    pub(super) person: bool,
}

impl MenuKeys {
    pub(super) fn new(cx: &mut Context<AiChatView>) -> Self {
        Self {
            new: cx.focus_handle(),
            more: cx.focus_handle(),
            attach: cx.focus_handle(),
            switcher: cx.focus_handle(),
            running: cx.focus_handle(),
            fix: cx.focus_handle(),
            handles: Default::default(),
            items: Default::default(),
            scroll: ScrollHandle::new(),
            first: false,
            by_key: false,
        }
    }

    /// The focus is on an item that is the person's decision.
    pub(super) fn on_person(&self, window: &Window) -> bool {
        let items = self.items.borrow();
        items.iter().any(|i| i.person && i.focus.is_focused(window))
    }

    /// Before the lists of a frame are built.
    pub(super) fn begin(&self) {
        self.items.borrow_mut().clear();
    }

    /// After they are built.
    pub(super) fn settle(&mut self, window: &mut Window, cx: &mut gpui::App) {
        let items = self.items.borrow();
        if let Some(first) = items.first()
            && std::mem::take(&mut self.first)
        {
            window.focus(&first.focus, cx);
        }
    }
}

/// A header button that is a stop of Tab.
pub(super) fn stop(button: Stateful<Div>, handle: &FocusHandle) -> Stateful<Div> {
    let ring = c(Palette::current().ui_text);
    button
        .border_1()
        .border_color(gpui::transparent_black())
        .track_focus(handle)
        .focus(move |b| b.border_color(ring))
}

impl MenuRow<'_> {
    /// The row, which does `act` by click and by key.
    pub(super) fn on_choose(
        self,
        cx: &mut Context<AiChatView>,
        act: impl Fn(&mut AiChatView, &mut Window, &mut Context<AiChatView>) + 'static,
    ) -> Stateful<Div> {
        let menu = &self.view.menu;
        let focus = menu
            .handles
            .borrow_mut()
            .entry(self.id)
            .or_insert_with(|| cx.focus_handle())
            .clone();
        let anchor = ScrollAnchor::for_handle(menu.scroll.clone());
        let act: Act = Rc::new(act);
        menu.items.borrow_mut().push(Item {
            focus: focus.clone(),
            anchor: anchor.clone(),
            person: self.person,
            act: act.clone(),
        });
        let p = Palette::current();
        let (selected, ring) = (c(p.tree_selection), c(p.ui_text));
        let dialog = self.view.open_menu() == Some(Menu::Dialog);
        self.row
            .track_focus(&focus)
            .focus(move |r| {
                if dialog {
                    r.border_color(ring)
                } else {
                    r.bg(selected)
                }
            })
            .anchor_scroll(Some(anchor))
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                // Keys are judged when they go down (`menu_key`).
                if !matches!(e, ClickEvent::Keyboard(_)) {
                    this.choose_item(&act, false, window, cx);
                }
            }))
    }
}

impl AiChatView {
    /// A button of a dialog. The `primary` one starts something: it is the person's decision, and
    /// no key a program sent presses it.
    pub(super) fn dialog_button(
        &self,
        id: &'static str,
        label: impl Into<Protected>,
        primary: bool,
        enabled: bool,
    ) -> MenuRow<'_> {
        // These rows decide what may start: their words come from protected files.
        let label = String::from(label.into());
        let sem = Semantics::new(Role::Button)
            .name(label.clone())
            .test_id(id)
            .enabled(enabled)
            .action(AxAction::Click);
        let row = crate::metrics::button(id, label, primary)
            .when(!enabled, |d| d.opacity(0.5))
            .relative()
            .semantics(if primary {
                sem.effects(&[Effect::Trust]).reserved(Reserved::Decision)
            } else {
                sem.effects(&[Effect::None])
            });
        MenuRow {
            view: self,
            id: id.into(),
            row,
            person: primary,
        }
    }

    /// Does what an item does; the keys go on in what it opened, else in the message field.
    fn choose_item(
        &mut self,
        act: &Act,
        by_key: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu.by_key = by_key;
        act(self, window, cx);
        match &self.popup {
            // It has a field of its own.
            Some(Popup::Headless(_)) => {}
            Some(_) => window.focus(&self.popup_focus, cx),
            None => window.focus(&self.home(cx), cx),
        }
        cx.notify();
    }

    /// The message field, or the window itself while it draws none.
    pub(super) fn home(&self, cx: &gpui::App) -> FocusHandle {
        let terminal = self
            .shown_entry()
            .is_some_and(|s| s.kind == Kind::ClaudeCode);
        let confined = self
            .agents
            .as_ref()
            .is_some_and(|a| a.read(cx).confined_screen(&self.shown).is_some());
        if self.shown == CLAUDE_START || terminal || confined || self.ended() {
            self.focus.clone()
        } else {
            self.focus(cx)
        }
    }

    /// The Attach list shows the commits now: the keys go on in it when they chose Commit….
    pub(super) fn commits_listed(&mut self) {
        self.menu.first = std::mem::take(&mut self.menu.by_key);
    }

    fn open_menu(&self) -> Option<Menu> {
        match self.popup {
            Some(Popup::New) => Some(Menu::New),
            Some(Popup::More) => Some(Menu::More),
            Some(Popup::Find | Popup::Continue(_) | Popup::Headless(_) | Popup::Confined(_)) => {
                Some(Menu::Dialog)
            }
            _ if self.adding => Some(Menu::Attach),
            _ => None,
        }
    }

    fn menu_button(&self, menu: Menu) -> &FocusHandle {
        match menu {
            Menu::Dialog if !matches!(self.popup, Some(Popup::Continue(_))) => &self.menu.new,
            Menu::New => &self.menu.new,
            Menu::Switcher | Menu::Dialog => &self.menu.switcher,
            Menu::More => &self.menu.more,
            Menu::Attach => &self.menu.attach,
        }
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.close_popup(cx);
        self.adding = false;
        self.commits = None;
    }

    /// Shows or hides the Attach list.
    pub(super) fn toggle_adding(&mut self, cx: &mut Context<Self>) {
        self.adding = !self.adding;
        self.commits = None;
        cx.notify();
    }

    /// The chat's Attach button is drawn.
    pub(super) fn can_attach(&self, cx: &gpui::App) -> bool {
        self.shown == self.chat_id && not_ready(cx).is_none()
    }

    /// Whether one more plan session was refused and the refusal stands.
    fn plan_limit(&self, cx: &gpui::App) -> Option<String> {
        let agents = self.agents.as_ref()?.read(cx);
        agents.plan_limit().map(str::to_owned)
    }

    /// The stop of its **Show**, while it is drawn.
    pub(super) fn plan_limit_stop(&self, cx: &gpui::App) -> Option<FocusHandle> {
        self.plan_limit(cx).map(|_| self.menu.running.clone())
    }

    /// The refusal of one more plan session with **Show** (`SPEC-0368` behaviour 32), beside the
    /// chat, an agent session and the start card alike.
    pub(super) fn plan_limit_line(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let said = self.plan_limit(cx)?;
        let show = ferris_idea_ai::claude_plan::Reason::SessionLimit(0).fix();
        let ring = c(Palette::current().ui_text);
        let button = super::small_button("ai-plan-limit-show", show)
            .track_focus(&self.menu.running)
            .focus(move |b| b.border_color(ring));
        Some(
            gpui::div()
                .flex_none()
                .w_full()
                .min_w_0()
                .px_3()
                .py_1()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    gpui::div().flex_1().min_w_0().child(
                        crate::agents_view::text_block(said.clone())
                            .relative()
                            .semantics(
                                Semantics::new(Role::Status)
                                    .name(said)
                                    .test_id("agents-note"),
                            )
                            .text_xs()
                            .text_color(c(Palette::current().ui_muted)),
                    ),
                )
                .child(
                    button
                        .relative()
                        .semantics(
                            Semantics::new(Role::Button)
                                .name(show)
                                .test_id("ai-plan-limit-show")
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .on_click(cx.listener(|this, e: &ClickEvent, window, cx| {
                            // Keys are judged when they go down (`menu_key`).
                            if !matches!(e, ClickEvent::Keyboard(_)) {
                                this.show_running(window, cx);
                            }
                        })),
                )
                .into_any_element(),
        )
    }

    /// Goes to the running plan sessions: the switcher with the first of them chosen.
    fn show_running(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(agents) = &self.agents {
            agents.update(cx, |a, cx| a.close_plan_limit(cx));
        }
        self.open_popup(Popup::Switcher, Some(window), cx);
        self.choose_plan_session();
    }

    /// A key on one of the buttons or in the open list. Whether it was taken.
    pub(super) fn menu_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;
        let m = &k.modifiers;
        if m.alt || m.control || m.platform {
            return false;
        }
        let key = k.key.as_str();
        let press = matches!(key, "enter" | "space");
        if press && self.menu.running.is_focused(window) && self.plan_limit(cx).is_some() {
            if !event.is_held {
                self.show_running(window, cx);
            }
            return true;
        }
        let open = self.open_menu();
        let on = [Menu::New, Menu::More, Menu::Attach, Menu::Switcher]
            .into_iter()
            .find(|which| self.menu_button(*which).is_focused(window));
        if let Some(which) = on
            && open != Some(which)
        {
            if !press && key != "down" {
                return false;
            }
            if !event.is_held {
                self.close_menu(cx);
                match which {
                    Menu::Switcher | Menu::Dialog => {
                        self.open_popup(Popup::Switcher, Some(window), cx);
                        return true;
                    }
                    Menu::New => self.open_popup(Popup::New, None, cx),
                    Menu::More => self.open_popup(Popup::More, None, cx),
                    Menu::Attach => self.toggle_adding(cx),
                }
                self.menu.first = true;
            }
            return true;
        }
        let Some(open) = open else {
            return false;
        };
        let items = self.menu.items.borrow();
        let at = items.iter().position(|i| i.focus.is_focused(window));
        // The Attach list stands beside the field, which keeps its own keys.
        if open == Menu::Attach && at.is_none() && on.is_none() {
            return false;
        }
        // The prompt of Run once is a stop beside the buttons and keeps its own keys.
        let field = matches!(self.popup, Some(Popup::Headless(_)))
            .then(|| self.headless_field.read(cx).focus());
        if field.as_ref().is_some_and(|f| f.is_focused(window)) && !matches!(key, "tab" | "escape")
        {
            return false;
        }
        let button = self.menu_button(open).clone();
        let to = match key {
            "escape" => {
                drop(items);
                self.close_menu(cx);
                window.focus(&button, cx);
                return true;
            }
            "up" | "tab" if key == "up" || m.shift => match at {
                Some(at) => at.checked_sub(1),
                None => items.len().checked_sub(1),
            },
            "down" | "tab" => Some(at.map_or(0, |at| at + 1)),
            // Return on the button of the open list goes into it, as on the Mode control.
            _ if press && on.is_some() => Some(0),
            _ if press => {
                let program =
                    semantics::is_synthesized() || gpui::key_origin() == gpui::KeyOrigin::Program;
                let act = at
                    .map(|at| &items[at])
                    .filter(|i| !(event.is_held || program && i.person))
                    .map(|i| i.act.clone());
                drop(items);
                if let Some(act) = act {
                    self.choose_item(&act, true, window, cx);
                }
                return true;
            }
            _ => return false,
        };
        let to = to.and_then(|to| items.get(to));
        // A dialog keeps the keys: past its last button comes its field or its first button.
        let round = (open == Menu::Dialog && field.is_none())
            .then(|| {
                if at == Some(0) {
                    items.last()
                } else {
                    items.first()
                }
            })
            .flatten();
        match to.or(round) {
            Some(item) => {
                window.focus(&item.focus, cx);
                item.anchor.scroll_to(window, cx);
            }
            None => window.focus(field.as_ref().unwrap_or(&button), cx),
        }
        cx.notify();
        true
    }
}
