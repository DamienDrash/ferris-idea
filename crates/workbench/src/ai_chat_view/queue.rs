//! The prompt queue of the AI Chat window (`SPEC-0363` behaviours 27, 49–52, 55, 67, 68): the
//! list above the composer of the shown chat or hosted agent, in the order the items go; reorder by
//! the drag handle, ⌥↑ / ⌥↓, ⌥⇧↑ / ⌥⇧↓ and the item's context menu; edit in place (only the
//! person's own items); remove with ⌘Z; pause and resume. Every change is announced once.
//!
//! The queue itself is the registry's (`ferris_idea_core::ai_sessions::queue`): it sends the first
//! item at Ready and never while the session needs the person or is paused. The window only keeps
//! the chips' content of its own items, which the registry's composer reads when an item goes.

use ferris_idea_i18n::{protected, t};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ferris_idea_ai::Attachment;
use ferris_idea_core::ai_sessions::queue::{Item, Move, Origin, Pause, Queue, Wait, plain_prompt};
use ferris_idea_core::ai_sessions::{Kind, Registry, Status};
use gpui::{
    AnyElement, Context, Div, Entity, FocusHandle, KeyDownEvent, Window, div, prelude::*, px,
};

use super::{AiChatEvent, AiChatView};
use crate::editor_view::EditorView;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// The chips' content of the window's agent items, by session and item: read once, when the item
/// goes (the registry's composer).
type Bodies = Arc<Mutex<HashMap<(String, u64), Vec<(String, String)>>>>;

/// The rows shown before the list scrolls (behaviour 50).
const ROWS_SHOWN: f32 = 3.;
const ROW_HEIGHT: f32 = 26.;

/// What the queue remembers between frames.
pub(super) struct QueueUi {
    /// The list: one Tab stop, ↑ / ↓ between items (behaviour 69).
    pub(super) focus: FocusHandle,
    /// The item with the keyboard focus.
    cursor: Option<u64>,
    /// The item being edited (session, item) and its inline field.
    editing: Option<(String, u64)>,
    field: Entity<EditorView>,
    /// The item whose context menu is open.
    menu: Option<u64>,
    /// The last change, announced once (behaviour 68), worded where it is drawn so that it
    /// follows the window's language (`SPEC-0369` behaviour 14).
    announce: Option<Announced>,
    bodies: Bodies,
    /// The chat items' chips, sent with them.
    attachments: HashMap<(String, u64), Vec<Attachment>>,
}

impl QueueUi {
    /// The queue's state; installs the composer that gives the window's agent items their chips'
    /// content when they go.
    pub(super) fn new<T>(registry: &Registry, cx: &mut Context<T>) -> Self {
        let bodies: Bodies = Arc::default();
        let held = bodies.clone();
        registry.set_composer(Arc::new(move |id: &str, item: &Item| {
            let context = held
                .lock()
                .ok()
                .and_then(|mut m| m.remove(&(id.to_owned(), item.id)));
            Ok(match context {
                Some(context) => {
                    let mut text = plain_prompt(&Item {
                        chips: Vec::new(),
                        ..item.clone()
                    })
                    .trim_end()
                    .to_owned();
                    for (label, body) in context {
                        // not-shown: for the agent
                        text.push_str(&format!("\n\nContext — {label}:\n```\n{body}\n```"));
                    }
                    text
                }
                None => plain_prompt(item),
            })
        }));
        Self {
            focus: cx.focus_handle(),
            cursor: None,
            editing: None,
            field: cx.new(EditorView::field),
            menu: None,
            announce: None,
            bodies,
            attachments: HashMap::new(),
        }
    }
}

// not-shown: kept in the registry, where agents read them; `pause_reason` words them
const NOT_SHOWN: &str = "show the chat to send it";
// not-shown: kept in the registry, where agents read them; `pause_reason` words them
const NOT_SENT: &str = "the question could not be sent";

/// Why the first message could not be sent, for the window; other words are an agent's.
fn pause_reason(why: &str) -> String {
    match why {
        NOT_SHOWN => t!("ai-chat-queue-why-hidden"),
        NOT_SENT => t!("ai-chat-queue-why-unknown"),
        other => other.to_owned(),
    }
}

/// The heading above the queue (behaviours 50, 52): of the session `name`, or of the chat.
fn heading(q: &Queue, name: Option<&str>, status: Status) -> String {
    match (q.wait(status), name) {
        (Wait::Paused(Pause::Stopped), _) => t!("ai-chat-queue-stopped"),
        (Wait::Paused(Pause::Ended), Some(name)) => t!("ai-chat-queue-ended", name = name),
        (Wait::Paused(Pause::Ended), None) => t!("ai-chat-queue-ended-chat"),
        (Wait::Paused(Pause::SendFailed(why)), _) => {
            t!("ai-chat-queue-failed", why = pause_reason(&why))
        }
        (Wait::NeedsYou, Some(name)) => t!("ai-chat-queue-waits", name = name),
        (Wait::NeedsYou, None) => t!("ai-chat-queue-waits-chat"),
        (Wait::InOrder, _) => t!("ai-chat-queue-order", n = q.len()),
    }
}

/// Who put a message into the queue.
fn origin_words(origin: &Origin) -> String {
    match origin {
        Origin::Person => t!("ai-chat-queue-by-you"),
        Origin::Client(name) => t!("ai-chat-queue-by", name = name.as_str()),
    }
}

/// An item dragged by its handle.
#[derive(Clone)]
pub(super) struct QueueDrag {
    id: u64,
    label: String,
}

/// The first line of an item's text as it may be drawn.
fn first_line(item: &Item) -> String {
    let line = item.text.lines().next().unwrap_or("").trim();
    ferris_idea_ai::context::mask_secrets(line).0
}

/// The accessible name of the item at `at` of `n` (behaviour 67): "1 of 3: Run the tests, 1 chip".
fn item_name(item: &Item, at: usize, n: usize) -> String {
    let mut name = t!(
        "ai-chat-queue-item",
        at = at + 1,
        n = n,
        text = first_line(item)
    );
    if !item.chips.is_empty() {
        name.push_str(&format!(
            ", {}",
            t!("ai-chat-queue-chips", n = item.chips.len())
        ));
    }
    if item.reason {
        name.push_str(&format!(", {}", protected!("ai-chat-asks-reason")));
    }
    if item.origin != Origin::Person {
        name.push_str(&format!(", {}", origin_words(&item.origin)));
    }
    name
}

/// The words of one change of the queue, in the language in use when they are asked for.
type Announced = std::rc::Rc<dyn Fn() -> String>;

fn announced(words: impl Fn() -> String + 'static) -> Announced {
    std::rc::Rc::new(words)
}

impl AiChatView {
    /// The session whose queue the window shows: the chat or a hosted agent (Claude Code has none).
    fn queue_session(&self) -> Option<String> {
        if self.shown == self.chat_id {
            return Some(self.shown.clone());
        }
        self.shown_entry()
            .filter(|s| matches!(s.kind, Kind::Agent | Kind::ClaudePlan))
            .map(|s| s.id.clone())
    }

    /// The shown session's queue (tests, the list).
    pub fn shown_queue(&self) -> Option<Queue> {
        self.sessions_registry.queue(&self.queue_session()?)
    }

    /// The last queue change announced (tests, behaviour 68).
    pub fn queue_announcement(&self) -> String {
        self.queue
            .announce
            .as_ref()
            .map_or_else(String::new, |a| a())
    }

    /// The shown session as the queue sees it: chat answers stream, agents have their status.
    fn queue_status(&self) -> Status {
        if self.shown == self.chat_id {
            return if self.busy {
                Status::Working
            } else {
                Status::Ready
            };
        }
        self.shown_entry().map_or(Status::Ready, |s| s.status)
    }

    /// Whether Enter queues now (behaviours 49, 52): while the answerer is busy or waits for a
    /// decision, and while queued items wait their turn; at Ready with an empty or paused queue
    /// Enter sends at once.
    pub fn queues_now(&self) -> bool {
        let Some(id) = self.queue_session() else {
            return false;
        };
        let waiting = self
            .sessions_registry
            .queue(&id)
            .is_some_and(|q| !q.is_empty() && q.paused().is_none());
        waiting
            || matches!(
                self.queue_status(),
                Status::Working | Status::NoSignOfLife | Status::NeedsApproval
            )
    }

    /// Enter in the composer: queues while busy, else sends.
    pub(super) fn enter(&mut self, cx: &mut Context<Self>) {
        // The status as it is now, not as of the last look: a request that just came makes Enter
        // queue.
        self.latest = self.sessions_registry.sessions();
        if self.queues_now() {
            self.queue_prompt(cx);
        } else if self.shown == self.chat_id {
            self.ask(None, cx);
        } else {
            self.send_to_agent(cx);
        }
    }

    /// Puts the field's text and its chips at the end of the shown session's queue
    /// (behaviour 49); the field empties.
    pub fn queue_prompt(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.queue_session() else {
            return false;
        };
        let text = self.question(cx).trim_end().to_owned();
        let chat = id == self.chat_id;
        if chat && crate::appearance::ide_settings(cx).ai.enabled {
            self.offered_attachment(cx);
        }
        let labels = if chat {
            self.chips()
        } else {
            self.agents
                .as_ref()
                .map(|a| a.read(cx).context_labels())
                .unwrap_or_default()
        };
        match self
            .sessions_registry
            .queue_add(&id, &text, &labels, Origin::Person)
        {
            Ok(item) => {
                if chat {
                    let chips = std::mem::take(&mut self.attachments);
                    self.queue.attachments.insert((id.clone(), item), chips);
                    self.publish(cx);
                } else if let Some(a) = self.agents.clone() {
                    let context = a.update(cx, |a, cx| a.take_context(cx));
                    if let Ok(mut m) = self.queue.bodies.lock() {
                        m.insert((id.clone(), item), context);
                    }
                }
                self.input.update(cx, |f, cx| f.set_text("", cx));
                let n = self.sessions_registry.queue(&id).map_or(1, |q| q.len());
                self.queue_result(
                    Ok(announced(move || t!("ai-chat-queue-added", at = n, n = n))),
                    cx,
                );
            }
            Err(e) => self.queue_result(Err(e), cx),
        }
        true
    }

    /// Sends the chat items the registry found due (behaviour 52) as the person's questions; the
    /// field and its chips stay as typed. An item that cannot go now is put back, paused.
    pub(super) fn send_due_chats(&mut self, cx: &mut Context<Self>) {
        for (id, item) in self.sessions_registry.take_chat_sends() {
            let key = (id.clone(), item.id);
            let chips = self.queue.attachments.remove(&key).unwrap_or_default();
            if id != self.chat_id || self.busy {
                self.queue.attachments.insert(key, chips);
                let _ = self
                    .sessions_registry
                    .queue_put_back(&id, item, Some(NOT_SHOWN.into()));
                continue;
            }
            let typed = self.question(cx);
            let mine = std::mem::replace(&mut self.attachments, chips);
            let offered = std::mem::replace(&mut self.context_on, false);
            self.ask(Some(&item.text), cx);
            let left = std::mem::replace(&mut self.attachments, mine);
            self.context_on = offered;
            self.input.update(cx, |f, cx| f.set_text(&typed, cx));
            if !self.busy {
                self.queue.attachments.insert(key, left);
                let why = self.error.clone().unwrap_or_else(|| NOT_SENT.into());
                let _ = self.sessions_registry.queue_put_back(&id, item, Some(why));
            }
        }
    }

    fn queue_result(&mut self, r: Result<Announced, String>, cx: &mut Context<Self>) {
        let announce = r.unwrap_or_else(|why| announced(move || crate::crate_words::said(&why)));
        let said = announce();
        self.queue.announce = Some(announce);
        cx.emit(AiChatEvent::Say(said, super::Hear::Polite));
        cx.notify();
    }

    /// Moves item `item` of the shown queue (behaviour 51) and announces where it went.
    pub fn queue_move(&mut self, item: u64, to: Move, cx: &mut Context<Self>) {
        let Some(id) = self.queue_session() else {
            return;
        };
        let r = self.sessions_registry.queue_move(&id, item, to).map(|at| {
            let n = self.sessions_registry.queue(&id).map_or(0, |q| q.len());
            announced(move || t!("ai-chat-queue-moved", at = at + 1, n = n))
        });
        self.queue.cursor = Some(item);
        self.queue.menu = None;
        self.queue_result(r, cx);
    }

    /// Removes item `item` at once (behaviour 51); ⌘Z puts it back.
    pub fn queue_remove(&mut self, item: u64, cx: &mut Context<Self>) {
        let Some(id) = self.queue_session() else {
            return;
        };
        let r = self.sessions_registry.queue_remove(&id, item).map(|_| {
            if self.queue.editing == Some((id.clone(), item)) {
                self.queue.editing = None;
            }
            self.queue.cursor = self
                .sessions_registry
                .queue(&id)
                .and_then(|q| q.items().first().map(|i| i.id));
            announced(|| t!("ai-chat-queue-removed"))
        });
        self.queue.menu = None;
        self.queue_result(r, cx);
    }

    /// Puts the last removed item back in its place (⌘Z).
    pub fn queue_restore(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.queue_session() else {
            return;
        };
        let r = self.sessions_registry.queue_restore(&id).map(|at| {
            let q = self.sessions_registry.queue(&id);
            self.queue.cursor = q.as_ref().and_then(|q| q.items().get(at).map(|i| i.id));
            let n = q.map_or(0, |q| q.len());
            announced(move || t!("ai-chat-queue-back", at = at + 1, n = n))
        });
        self.queue_result(r, cx);
    }

    /// Pauses or resumes the shown queue (behaviour 52).
    pub fn queue_pause(&mut self, pause: bool, cx: &mut Context<Self>) {
        let Some(id) = self.queue_session() else {
            return;
        };
        let r = if pause {
            self.sessions_registry
                .queue_pause(&id)
                .map(|_| announced(|| ferris_idea_i18n::t!("f-queue-paused")))
        } else {
            self.sessions_registry
                .queue_resume(&id)
                .map(|_| announced(|| ferris_idea_i18n::t!("f-queue-resumed")))
        };
        self.queue_result(r, cx);
    }

    /// Opens item `item` in an inline field in its place (only the person's own items): it is not
    /// sent while so (behaviour 51).
    pub fn queue_begin_edit(&mut self, item: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.queue_session() else {
            return;
        };
        let text = self
            .sessions_registry
            .queue(&id)
            .and_then(|q| q.items().iter().find(|i| i.id == item).cloned())
            .map(|i| i.text);
        self.queue.menu = None;
        match self
            .sessions_registry
            .queue_begin_edit(&id, item, &Origin::Person)
        {
            Ok(()) => {
                self.queue
                    .field
                    .update(cx, |f, cx| f.set_text(&text.unwrap_or_default(), cx));
                self.queue.editing = Some((id, item));
                self.queue.cursor = Some(item);
                let f = self.queue.field.read(cx).focus();
                window.focus(&f, cx);
            }
            Err(e) => self.queue_result(Err(e), cx),
        }
        cx.notify();
    }

    /// Enter in the inline field: keeps the change.
    fn queue_keep_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, item)) = self.queue.editing.clone() else {
            return;
        };
        let text = self.queue.field.read(cx).state.buffer.text();
        let chips = self
            .sessions_registry
            .queue(&id)
            .and_then(|q| q.items().iter().find(|i| i.id == item).cloned())
            .map(|i| i.chips)
            .unwrap_or_default();
        let r = self
            .sessions_registry
            .queue_edit(&id, item, &Origin::Person, text.trim_end(), &chips)
            .map(|_| announced(|| ferris_idea_i18n::t!("f-queue-edited")));
        if r.is_ok() {
            self.queue.editing = None;
            window.focus(&self.queue.focus, cx);
        }
        self.queue_result(r, cx);
    }

    /// Escape in an edit (behaviour 55 step 2): the item stays as it was; the focus goes back to
    /// the list. Whether an edit was open.
    pub(super) fn queue_cancel_edit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((id, item)) = self.queue.editing.take() else {
            return false;
        };
        let _ = self.sessions_registry.queue_cancel_edit(&id, item);
        window.focus(&self.queue.focus, cx);
        cx.notify();
        true
    }

    /// Escape on the item's context menu (behaviour 55 step 1). Whether one was open.
    pub(super) fn queue_close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.queue.menu.take().is_none() {
            return false;
        }
        window.focus(&self.queue.focus, cx);
        cx.notify();
        true
    }

    /// The queue's keys (behaviour 51, 69): in the inline field Enter keeps; in the list ↑ / ↓
    /// choose, ⌥↑ / ⌥↓ move one place, ⌥⇧↑ / ⌥⇧↓ to the top or bottom, Enter edits, ⌫ removes,
    /// ⌘Z puts the removed one back. Whether the key was taken.
    pub(super) fn queue_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;
        if self.queue.editing.is_some() && self.queue.field.read(cx).focus().is_focused(window) {
            if k.key == "enter" && !k.modifiers.shift && !k.modifiers.alt {
                self.queue_keep_edit(window, cx);
                return true;
            }
            return false;
        }
        if !self.queue.focus.is_focused(window) {
            return false;
        }
        let Some(q) = self.shown_queue() else {
            return false;
        };
        let ids: Vec<u64> = q.items().iter().map(|i| i.id).collect();
        if k.key == "z" && k.modifiers.secondary(cx) && !k.modifiers.shift {
            self.queue_restore(cx);
            return true;
        }
        let Some(&first) = ids.first() else {
            return false;
        };
        let cur = self
            .queue
            .cursor
            .filter(|c| ids.contains(c))
            .unwrap_or(first);
        let at = ids.iter().position(|i| *i == cur).unwrap_or(0);
        let (alt, shift) = (k.modifiers.alt, k.modifiers.shift);
        match k.key.as_str() {
            "up" if alt => self.queue_move(cur, if shift { Move::Top } else { Move::Up }, cx),
            "down" if alt => {
                self.queue_move(cur, if shift { Move::Bottom } else { Move::Down }, cx)
            }
            "up" => self.queue.cursor = Some(ids[at.saturating_sub(1)]),
            "down" => self.queue.cursor = Some(ids[(at + 1).min(ids.len() - 1)]),
            "enter" => self.queue_begin_edit(cur, window, cx),
            "backspace" | "delete" => self.queue_remove(cur, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    /// The queue above the composer (behaviour 50): its heading with Pause or Resume, at most
    /// three rows before it scrolls, and the announcement of the last change. Nothing while empty.
    pub(super) fn queue_list(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.queue_session()?;
        let q = self.sessions_registry.queue(&id)?;
        if q.is_empty() {
            return None;
        }
        let p = Palette::current();
        let subject = if id == self.chat_id {
            None
        } else {
            Some(
                self.shown_entry()
                    .map_or_else(|| id.clone(), |s| s.name.clone()),
            )
        };
        let heading = heading(&q, subject.as_deref(), self.queue_status());
        let paused = q.paused().is_some();
        let n = q.len();
        let rows: Vec<AnyElement> = q
            .items()
            .iter()
            .enumerate()
            .map(|(at, item)| self.queue_row(&id, item, at, n, cx))
            .collect();
        let (button, label, name) = if paused {
            (
                "ai-queue-resume",
                t!("ai-chat-queue-resume"),
                t!("ai-chat-queue-resume-name"),
            )
        } else {
            (
                "ai-queue-pause",
                t!("ai-chat-queue-pause"),
                t!("ai-chat-queue-pause-name"),
            )
        };
        Some(
            div()
                .flex_none()
                .px_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(c(p.ui_muted))
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Status)
                                        .name(heading.clone())
                                        .test_id("ai-queue-heading"),
                                )
                                .child(heading),
                        )
                        .child(
                            super::small_button(button, label)
                                .relative()
                                .semantics(super::button_semantics(
                                    &name,
                                    button.into(),
                                    Effect::None,
                                ))
                                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                    this.queue_pause(!paused, cx)
                                })),
                        ),
                )
                .child(
                    div()
                        .id("ai-queue")
                        .track_focus(&self.queue.focus)
                        .max_h(px(ROWS_SHOWN * ROW_HEIGHT))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .relative()
                        .semantics(
                            Semantics::new(Role::List)
                                .name(t!("ai-chat-queue-list", n = n))
                                .test_id("ai-queue")
                                .handles_keys(&["up", "down", "enter", "backspace", "delete"]),
                        )
                        .children(rows),
                )
                .when(self.queue.announce.is_some(), |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(c(p.ui_dim))
                            .relative()
                            .semantics(
                                Semantics::new(Role::Status)
                                    .name(self.queue_announcement())
                                    .test_id("ai-queue-announce"),
                            )
                            .child(self.queue_announcement()),
                    )
                })
                .into_any_element(),
        )
    }

    /// One item: drag handle, position, first line, chips, marks, Edit and Remove; its inline
    /// field while edited; its context menu.
    fn queue_row(
        &self,
        session: &str,
        item: &Item,
        at: usize,
        n: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let pos = at + 1;
        let id = item.id;
        let name = item_name(item, at, n);
        let own = item.origin == Origin::Person;
        let on = self.queue.cursor == Some(id);
        if self.queue.editing.as_ref() == Some(&(session.to_owned(), id)) {
            return div()
                .h(px(ROW_HEIGHT))
                .flex()
                .items_center()
                .gap_2()
                .child(format!("{pos}."))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h(px(crate::fonts::editor_line_height() + 6.))
                        .px_1()
                        .border_1()
                        .border_color(c(p.focus))
                        .rounded(px(4.))
                        .overflow_hidden()
                        .relative()
                        .semantics(
                            Semantics::new(Role::TextInput)
                                .name(t!("ai-chat-queue-edit-name", at = pos))
                                .test_id("ai-queue-edit-field")
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .child(self.queue.field.clone()),
                )
                .children(
                    (!item.chips.is_empty()).then(|| div().text_xs().child(item.chips.join(", "))),
                )
                .into_any_element();
        }
        let small = |tid: String, label: String, what: String| {
            super::small_button(gpui::SharedString::from(tid.clone()), label)
                .relative()
                .semantics(super::button_semantics(&what, tid, Effect::None))
        };
        let row = div()
            .id(("ai-queue-row", id))
            .h(px(ROW_HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px_1()
            .rounded(px(4.))
            .when(on, |d| d.bg(c(p.tree_selection_inactive)))
            .relative()
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(name.clone())
                    .test_id(format!("ai-queue-item-{pos}"))
                    .selected(on)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .child(
                div()
                    .id(("ai-queue-handle", id))
                    .cursor_grab()
                    .text_color(c(p.ui_dim))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(t!("ai-chat-queue-drag", name = name.as_str()))
                            .test_id(format!("ai-queue-handle-{pos}"))
                            .effects(&[Effect::None]),
                    )
                    .child("⠿")
                    .on_drag(
                        QueueDrag {
                            id,
                            label: first_line(item),
                        },
                        |d, _, _, cx| cx.new(|_| crate::remote_view::DragGhost(d.label.clone())),
                    ),
            )
            .child(div().text_color(c(p.ui_dim)).child(format!("{pos}.")))
            .child(div().flex_1().min_w_0().truncate().child(first_line(item)))
            .when(!item.chips.is_empty(), |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .child(format!("📎 {}", item.chips.len())),
                )
            })
            .when(item.reason, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .child(String::from(protected!("ai-chat-asks-reason"))),
                )
            })
            .when(!own, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .child(origin_words(&item.origin)),
                )
            })
            .when(own, |d| {
                d.child(
                    small(
                        format!("ai-queue-edit-{pos}"),
                        t!("ai-chat-queue-edit"),
                        t!("ai-chat-queue-edit-name", at = pos),
                    )
                    .on_click(cx.listener(
                        move |this, _: &gpui::ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.queue_begin_edit(id, window, cx)
                        },
                    )),
                )
            })
            .child(
                small(
                    format!("ai-queue-remove-{pos}"),
                    t!("common-remove"),
                    t!("ai-chat-queue-remove-name", at = pos),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.queue_remove(id, cx)
                })),
            )
            .drag_over::<QueueDrag>(move |s, _, _, _| s.bg(c(p.tree_hover)))
            .on_drop(cx.listener(move |this, d: &QueueDrag, _, cx| {
                this.queue_move(d.id, Move::To(at), cx)
            }))
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.queue.focus, cx);
                this.queue.cursor = Some(id);
                cx.notify();
            }));
        let row = crate::mouse::on_secondary_click(row, {
            let this = cx.entity().downgrade();
            move |_, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    window.focus(&this.queue.focus, cx);
                    this.queue.cursor = Some(id);
                    this.queue.menu = Some(id);
                    cx.notify();
                });
            }
        });
        div()
            .child(row)
            .when(self.queue.menu == Some(id), |d| {
                d.child(self.queue_menu(id, own, cx))
            })
            .into_any_element()
    }

    /// The item's context menu: Move to top, Move to bottom, Edit, Remove.
    fn queue_menu(&self, id: u64, own: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let entry = |tid: &'static str, label: String| -> gpui::Stateful<Div> {
            Self::popup_row(
                tid.into(),
                label.clone(),
                Role::MenuItem,
                Effect::None,
                false,
            )
            .child(label)
        };
        let menu = crate::metrics::menu_frame()
            .bg(c(p.island))
            .min_w(px(180.))
            .relative()
            .semantics(
                Semantics::new(Role::Menu)
                    .name(t!("ai-chat-queue-menu"))
                    .test_id("ai-queue-menu"),
            )
            .child(
                entry("ai-queue-menu-top", t!("ai-chat-queue-top")).on_click(cx.listener(
                    move |this, _: &gpui::ClickEvent, _, cx| this.queue_move(id, Move::Top, cx),
                )),
            )
            .child(
                entry("ai-queue-menu-bottom", t!("ai-chat-queue-bottom")).on_click(cx.listener(
                    move |this, _: &gpui::ClickEvent, _, cx| this.queue_move(id, Move::Bottom, cx),
                )),
            )
            .when(own, |d| {
                d.child(
                    entry("ai-queue-menu-edit", t!("ai-chat-queue-edit")).on_click(cx.listener(
                        move |this, _: &gpui::ClickEvent, window, cx| {
                            this.queue_begin_edit(id, window, cx)
                        },
                    )),
                )
            })
            .child(entry("ai-queue-menu-remove", t!("common-remove")).on_click(
                cx.listener(move |this, _: &gpui::ClickEvent, _, cx| this.queue_remove(id, cx)),
            ))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.queue.menu = None;
                cx.notify();
            }));
        div()
            .h(px(0.))
            .child(
                gpui::deferred(
                    gpui::anchored()
                        .snap_to_window_with_margin(px(4.))
                        .child(menu),
                )
                .with_priority(2),
            )
            .into_any_element()
    }

    /// The one Escape rule (behaviour 55), after the header's popups and the dock's reason field
    /// had their turn: the queue's menu and the chat's + list, link question and preview; the
    /// inline steps; Stop of running work (never of a session waiting for the person); the newest
    /// chip of an empty composer; else the editor. ⇧Escape hides the window.
    pub(super) fn escape(&mut self, shift: bool, window: &mut Window, cx: &mut Context<Self>) {
        if shift {
            cx.emit(AiChatEvent::Hide);
            return;
        }
        // 1. popups
        if self.queue_close_menu(window, cx) {
            return;
        }
        if self.pending_link.is_some() || self.adding || self.preview.is_some() {
            self.pending_link = None;
            self.adding = false;
            self.commits = None;
            self.preview = None;
            cx.notify();
            return;
        }
        // 2. inline steps
        if self.cancel_reason(window, cx) || self.queue_cancel_edit(window, cx) {
            return;
        }
        // 3. running work, by the status as it is now: a request that just came makes the session
        // wait for the person, and that one is never stopped.
        self.latest = self.sessions_registry.sessions();
        let running = if self.shown == self.chat_id {
            self.busy
        } else {
            self.shown_entry()
                .is_some_and(|s| matches!(s.status, Status::Working | Status::NoSignOfLife))
        };
        if running {
            self.stop_shown(cx);
            return;
        }
        // 4. the newest chip of an empty composer
        if self.question(cx).is_empty() {
            if self.shown == self.chat_id && !self.attachments.is_empty() {
                self.attachments.pop();
                self.publish(cx);
                cx.notify();
                return;
            }
            if self.shown != self.chat_id
                && let Some(a) = self.agents.clone()
            {
                let n = a.read(cx).context_labels().len();
                if n > 0 {
                    a.update(cx, |a, cx| a.remove_context(n - 1, cx));
                    return;
                }
            }
        }
        // 5. back to the editor; the window stays
        cx.emit(AiChatEvent::FocusEditor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_named_by_position_chips_and_marks() {
        let mut q = Queue::default();
        q.add(
            "Run the tests\nand more",
            &["src/a.rs".into()],
            Origin::Person,
        )
        .unwrap();
        q.add_reason("only unit tests").unwrap();
        q.add("lint", &[], Origin::Client("ci".into())).unwrap();
        let names: Vec<String> = q
            .items()
            .iter()
            .enumerate()
            .map(|(i, it)| item_name(it, i, q.len()))
            .collect();
        assert_eq!(
            names,
            [
                "1 of 3: only unit tests, reason for Don't allow",
                "2 of 3: Run the tests, 1 chip",
                "3 of 3: lint, added by ci",
            ]
        );
    }
}
