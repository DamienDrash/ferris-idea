//! The person's Return acts on what the person chose (`SPEC-0319` v24 behaviour 56i): once an external
//! client operated a window, a key that the client could not press itself does nothing where the client
//! changed what it would act on, until the person moves the mark, the focus or clicks. One state for
//! each window, asked before a dialog, a popup, the keymap or a view gets the key.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use ferris_idea_i18n::protected;
use ferris_idea_uidriver::engine::Keys;
use ferris_idea_uidriver::standing::{
    Marks, PersonKey, Standing, click_reaches, could_press, marked_since, marks, person_key,
    place_of_keys, place_under, stands_for_itself,
};
use ferris_idea_uidriver::tree::Tree;
use ferris_idea_uidriver::{Grants, KeyPress, Live, Modifier, Rect};
use gpui::{
    AnyElement, App, DispatchPhase, KeystrokeEvent, MouseDownEvent, WeakFocusHandle, Window, div,
    point, prelude::*, px,
};

use crate::palette::Palette;
use crate::semantics::{self, Annotated, Consumer, Semantics};
use crate::workbench_view::c;

/// How an external client operates the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum By {
    /// A key that writes nothing.
    Key,
    /// Text, or a key that writes.
    Text,
    /// A press of the pointer there.
    Click(f32, f32),
    /// The pointer moves there or scrolls: a menu marks the item under it.
    Over(f32, f32),
    /// An action of the window by its name, or a choice in an open list.
    Action,
    /// A command that says where it goes: a file, a tool window, a page, closing what is open.
    Elsewhere,
}

/// What every text field and editor says of itself to the keys, described or not.
pub(crate) const EDITS_TEXT: &str = "EditsText";

type Place = Option<WeakFocusHandle>;

/// How the window was when a client first acted after the person's last choice.
#[derive(Clone)]
struct Left {
    /// Where the person left the keys.
    place: Place,
    standing: Option<Standing>,
    /// What was marked anywhere in the window.
    marks: Option<Marks>,
    /// A client acted while the keys were elsewhere: what it did there may count here as well, such as
    /// another field of a form.
    away: bool,
}

/// What clients did in a window where the person has not chosen since.
struct Acted {
    /// `None`: the person chose since, and only what is `touched` or in `named` still waits for them.
    left: Option<Left>,
    /// Where the input of clients went.
    touched: Vec<Place>,
    /// The dialogs, popups and panels in which clients acted or changed a mark, by name: one that
    /// opens again or gets the keys later may still show their choice.
    named: Vec<String>,
    /// Where the person last chose: that place leaves `named` with the next tree.
    arrived: Option<Place>,
    /// The place of the keys that the last tree was asked for.
    seen: Place,
    /// Where clients wrote.
    written: Vec<Place>,
    /// The rights that all of them have.
    rights: Grants,
    /// A key of the person was held back: how often, and where the line about it stands.
    said: Option<(u32, Option<Rect>)>,
    /// The keys may stand on a client's choice, so each frame needs its tree.
    watch: bool,
}

thread_local! {
    static ACTED: RefCell<HashMap<u64, Acted>> = RefCell::new(HashMap::new());
    /// The key being dispatched was held back.
    static HELD: Cell<bool> = const { Cell::new(false) };
}

fn place(window: &Window, cx: &App) -> Place {
    window.focused(cx).map(|f| f.downgrade())
}

/// Builds the tree of each frame while the keys of a window may stand on a client's choice.
fn watch_or_not() {
    let any = ACTED.with(|a| a.borrow().values().any(|a| a.watch));
    semantics::set_consumer(Consumer::Choice, any);
}

/// Forgets what clients did in a closed window.
pub(crate) fn forget(window: u64) {
    ACTED.with(|a| a.borrow_mut().remove(&window));
    watch_or_not();
}

impl Acted {
    /// The person goes on from `from`: what clients changed until now waits where it is.
    fn collect(&mut self, from: &Place, tree: Option<&Tree>) {
        let Some(left) = self.left.take() else {
            return;
        };
        if left.place != *from && !self.touched.contains(from) {
            self.touched.push(from.clone());
        }
        if let (Some(before), Some(tree)) = (&left.marks, tree) {
            marked_since(before, tree)
                .into_iter()
                .for_each(|name| self.name(Some(name)));
        }
    }

    fn name(&mut self, place: Option<String>) {
        if let Some(name) = place.filter(|n| !self.named.contains(n)) {
            self.named.push(name);
        }
    }

    /// Forgets the name of the place where the person chose, once a tree says it.
    fn settle(&mut self, here: &Place, tree: Option<&Tree>) {
        let Some(tree) = tree else { return };
        if self.arrived.take().is_some_and(|at| at == *here)
            && let Some(name) = place_of_keys(tree)
        {
            self.named.retain(|n| *n != name);
        }
    }

    fn waits_nowhere(&self) -> bool {
        self.touched.is_empty() && self.named.is_empty()
    }
}

/// The person chose where the keys are now; where else clients chose still waits for them. `arrived`:
/// that choice brought the keys there, so the last tree does not know the place.
fn chose(arrived: bool, window: &mut Window, cx: &App) {
    let here = place(window, cx);
    let id = semantics::window_id(window);
    let tree = semantics::tree(id);
    let changed = ACTED.with(|a| {
        let mut a = a.borrow_mut();
        let Some(acted) = a.get_mut(&id) else {
            return false;
        };
        let waited = acted.watch;
        let tree = tree.as_deref().filter(|_| waited);
        acted.collect(&here, tree);
        let other = |p: &Place| *p != here && p.as_ref().is_some_and(|p| p.upgrade().is_some());
        acted.touched.retain(other);
        acted.written.retain(other);
        if !arrived && let Some(name) = tree.and_then(place_of_keys) {
            acted.named.retain(|n| *n != name);
        }
        acted.watch = arrived && !acted.named.is_empty();
        acted.arrived = acted.watch.then(|| here.clone());
        (acted.said, acted.seen) = (None, here);
        let watch = acted.watch;
        if acted.waits_nowhere() {
            a.remove(&id);
        }
        waited || watch
    });
    if changed {
        watch_or_not();
        window.refresh();
    }
}

/// The person leaves `from` with the keys: whether a client chose where they go, the next tree says.
fn leaves(from: &Place, window: &mut Window, cx: &App) {
    let here = place(window, cx);
    let id = semantics::window_id(window);
    let tree = semantics::tree(id);
    ACTED.with(|a| {
        let mut a = a.borrow_mut();
        let Some(acted) = a.get_mut(&id) else { return };
        let tree = tree.as_deref().filter(|_| acted.watch);
        acted.collect(from, tree);
        (acted.said, acted.arrived) = (None, None);
        acted.watch = !acted.named.is_empty() || acted.touched.contains(&here);
        acted.seen = here;
        if acted.waits_nowhere() {
            a.remove(&id);
        }
    });
    watch_or_not();
    window.refresh();
}

/// Where the keys went without a key or a click of the person, such as by the menu bar, needs its tree.
fn look_where(window: &mut Window, cx: &mut App) {
    let here = place(window, cx);
    let id = semantics::window_id(window);
    let new = ACTED.with(|a| {
        let mut a = a.borrow_mut();
        let acted = (a.get_mut(&id)).filter(|a| !a.watch && a.seen != here);
        acted.map(|a| (a.watch, a.seen) = (true, here)).is_some()
    });
    if new {
        watch_or_not();
        window.defer(cx, |window, _| window.refresh());
    }
}

/// Before an external client operates `window` by [`client_acts`]: whether a frame must be drawn first,
/// so that its tree says where the person left the keys.
pub fn needs_a_frame(window: &Window) -> bool {
    semantics::set_consumer(Consumer::Choice, true);
    let id = semantics::window_id(window);
    !ACTED.with(|a| a.borrow().get(&id).is_some_and(|a| a.left.is_some()))
}

/// An external client with `grants` is about to operate `window`, or has just done so.
pub fn client_acts(by: By, grants: &Grants, window: &Window, cx: &App) {
    let id = semantics::window_id(window);
    let (tree, here) = (semantics::tree(id), place(window, cx));
    let reaches = match by {
        By::Key | By::Text => true,
        By::Click(x, y) => tree.as_ref().is_none_or(|t| click_reaches(t, x, y)),
        // Where the rows say which one is marked, the comparison with what the person left tells.
        By::Over(x, y) => tree.as_ref().is_none_or(|t| {
            let marked = Standing::of(t).is_some_and(|s| s.has_a_mark());
            click_reaches(t, x, y) && !marked && !stands_for_itself(t)
        }),
        By::Elsewhere => false,
        By::Action => !tree.as_ref().is_some_and(|t| stands_for_itself(t)),
    };
    ACTED.with(|a| {
        let mut a = a.borrow_mut();
        let acted = a.entry(id).or_insert_with(|| Acted {
            left: None,
            touched: Vec::new(),
            named: Vec::new(),
            arrived: None,
            seen: here.clone(),
            written: Vec::new(),
            rights: grants.clone(),
            said: None,
            watch: true,
        });
        let tree = tree.as_deref();
        acted.settle(&here, tree);
        let left = (acted.left).get_or_insert_with(|| Left {
            place: here.clone(),
            standing: tree.and_then(Standing::of),
            marks: tree.map(marks),
            away: false,
        });
        left.away |= left.place != here;
        acted.rights.0.retain(|r| grants.has(r));
        (acted.said, acted.watch) = (None, true);
        if reaches {
            acted.name(tree.and_then(place_of_keys));
            if !acted.touched.contains(&here) {
                acted.touched.push(here.clone());
            }
        }
        if let By::Click(x, y) = by {
            acted.name(tree.and_then(|t| place_under(t, x, y)));
        }
        if by == By::Text && !acted.written.contains(&here) {
            acted.written.push(here);
        }
    });
    watch_or_not();
}

/// Whether the key being dispatched was held back: views that read keys as early as this skip it.
pub(crate) fn held() -> bool {
    HELD.get()
}

/// The key of `event`, as the driver names keys, and whether it writes a character.
fn key_of(event: &KeystrokeEvent) -> (KeyPress, bool) {
    let (k, m) = (&event.keystroke, &event.keystroke.modifiers);
    let modifiers = [
        (m.platform, Modifier::Cmd),
        (m.control, Modifier::Ctrl),
        (m.alt, Modifier::Alt),
        (m.shift, Modifier::Shift),
        (m.function, Modifier::Fn),
    ];
    let writes = |t: &String| !t.is_empty() && !t.chars().any(char::is_control);
    let types = !m.platform && !m.control && k.key_char.as_ref().is_some_and(writes);
    let key = KeyPress {
        modifiers: (modifiers.into_iter())
            .filter_map(|(on, m)| on.then_some(m))
            .collect(),
        key: k.key.clone(),
    };
    (key, types)
}

/// Reads a key before anything in `window` gets it; whether it is held back.
pub fn hold_back(
    event: &KeystrokeEvent,
    keys: &dyn Keys,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    HELD.set(false);
    let id = semantics::window_id(window);
    // A client's own keys are judged by the driver.
    if semantics::is_synthesized() || !ACTED.with(|a| a.borrow().contains_key(&id)) {
        return false;
    }
    let person = !semantics::key_of_a_program();
    let (key, types) = key_of(event);
    let here = place(window, cx);
    let tree = semantics::tree(id);
    let (touched, written, left, tree) = ACTED.with(|a| {
        let mut a = a.borrow_mut();
        let a = a.get_mut(&id).expect("asked above");
        // Without a watch the last tree may be an old one.
        let tree = tree.filter(|_| a.watch);
        a.settle(&here, tree.as_deref());
        let on = |list: &[Place]| list.contains(&here);
        let name = tree.as_deref().and_then(place_of_keys);
        let named = name.is_some_and(|n| a.named.contains(&n));
        let touched = on(&a.touched) || named;
        (touched, on(&a.written), a.left.clone(), tree)
    });
    let now = tree.as_deref().and_then(Standing::of);
    // A client changed the text here by another way than its keys, such as an action that pastes.
    let written = written
        || (left.as_ref().filter(|l| l.place == here))
            .and_then(|l| l.standing.as_ref().zip(now.as_ref()))
            .is_some_and(|(was, now)| !was.same_text(now));
    let text = (event.context_stack.iter()).any(|c| c.contains(EDITS_TEXT));
    let mut follows = person;
    match person_key(tree.as_deref(), &key, types, text) {
        PersonKey::Chooses if person => {
            chose(false, window, cx);
            window.defer(cx, move |window, cx| {
                if place(window, cx) != here {
                    chose(true, window, cx);
                }
            });
            return false;
        }
        PersonKey::Types if person && !written => chose(false, window, cx),
        PersonKey::Acts => {
            let moved = left
                .is_some_and(|l| l.place != here || l.away || now.is_none() || l.standing != now);
            if !touched && !moved {
                if person {
                    chose(false, window, cx);
                }
            } else if (tree.as_deref()).is_some_and(|t| {
                ACTED.with(|a| could_press(t, &key, &a.borrow()[&id].rights, keys))
            }) {
                // What the key opens on a client's choice is not yet the person's.
                follows = false;
            } else {
                let at = tree.as_deref().and_then(Standing::at);
                ACTED.with(|a| {
                    if let Some(a) = a.borrow_mut().get_mut(&id) {
                        let count = a.said.map_or(0, |(n, _)| n);
                        a.said = Some((count + 1, at));
                    }
                });
                window.refresh();
                HELD.set(true);
                return true;
            }
        }
        _ => {}
    }
    if follows {
        window.defer(cx, move |window, cx| {
            if place(window, cx) != here {
                leaves(&here, window, cx);
            }
        });
    }
    false
}

/// Drawn over the window after a client operated it: a click of the person chooses, and the line says
/// why a key did nothing.
pub(crate) fn overlay(window: &Window) -> Option<AnyElement> {
    let id = semantics::window_id(window);
    let said = ACTED.with(|a| a.borrow().get(&id).map(|a| a.said))?;
    let clicks = gpui::canvas(
        |_, window, cx| look_where(window, cx),
        |_, _, window, _| {
            window.on_mouse_event(|_: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && !semantics::is_made_here() {
                    let from = place(window, cx);
                    leaves(&from, window, cx);
                    // Where the click leaves the keys.
                    window.defer(cx, |window, cx| chose(true, window, cx));
                }
            });
        },
    )
    .absolute()
    .size_0();
    let line = said.map(|(count, at)| {
        let p = Palette::current();
        let words = String::from(protected!("person-keys-client"));
        let at = at.unwrap_or(Rect::new(24., 24., 0., 0.));
        gpui::anchored()
            .position(point(px(at.x), px(at.y + at.h)))
            .snap_to_window_with_margin(px(8.))
            .child(
                div()
                    .relative()
                    .max_w(px(420.))
                    .px_3()
                    .py_2()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(c(p.accent))
                    .bg(c(p.popup))
                    .text_color(c(p.ui_text))
                    .text_size(px(13.))
                    // A new element each time, so that it is spoken again.
                    .semantics(Semantics::spoken(
                        format!("person-choice-{count}"),
                        words.clone(),
                        Live::Assertive,
                    ))
                    .child(words),
            )
    });
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .child(clicks)
            .children(line)
            .into_any_element(),
    )
}
