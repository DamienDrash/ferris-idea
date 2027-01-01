//! The agent inbox (`SPEC-0363` behaviours 59–66): over the editor area, everything agents need
//! from or hand to the person, in the five groups of `ferris_idea_core::ai_inbox`, one row of two
//! fixed-height lines per item. Enter or a click opens an item's target (and marks it seen);
//! Dismiss (⌫) hides an item outside Decide now, which leaves only when decided in its session;
//! dismissed items wait 7 days in a collapsed Dismissed section. The sources are read off the UI
//! thread when the inbox is shown and every five seconds while it is shown. Rows carry no Allow,
//! no sign-in and no other decision; agent and ticket text arrives masked, as plain text.

use ferris_idea_i18n::t;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_core::ai_inbox::{self as inbox, Group, Inbox, Item, Target};
use ferris_idea_core::ai_sessions::{self as sessions, Say};
use gpui::{
    App, Context, EventEmitter, FocusHandle, FontWeight, KeyDownEvent, UniformListScrollHandle,
    Window, div, prelude::*, px, uniform_list,
};

use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// The height of a row: two lines (behaviour 61).
const ROW: f32 = 40.;

/// What the inbox asks of the workbench.
pub enum InboxEvent {
    /// Show this target: a session in the AI Chat window, an item or a message in Tickets.
    Open(Target),
    /// Close the inbox.
    Close,
    /// The number of open items changed ("Open inbox (N)").
    Count(usize),
}

/// The grant file whose ticket store the inbox reads: beside the IDE settings.
pub fn grant_file(cx: &App) -> Option<PathBuf> {
    crate::appearance::ide_settings_file(cx)
        .and_then(|f| f.parent().map(|d| d.join(ferris_idea_core::GRANT_FILE)))
}

fn mask(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(text).0
}

/// Reads the inbox of the workspace at `root` (blocking: off the UI thread).
pub fn read(root: &Path, grant: Option<&Path>) -> Inbox {
    let registry = sessions::shared(root);
    let say = Say {
        now: sessions::unix_now(),
        offset: 0,
        mask: &mask,
    };
    let sessions = registry.sessions();
    let mut read = inbox::collect(root, grant, &sessions, &[], &inbox::person(), &say);
    // A session's row says its sentence in the window's language; the ticket behind it stays.
    for (_, items) in &mut read.groups {
        for item in items {
            let of = |s: &&sessions::Session| match &item.target {
                Target::Session { id } => *id == s.id,
                Target::Turn { session, .. } => *session == s.id,
                _ => false,
            };
            if let Some(s) = sessions.iter().find(of) {
                let shown = crate::ai_words::sentence(s, &say);
                item.sentence = item.sentence.replacen(&s.sentence(&say), &shown, 1);
            }
            said_row(item);
        }
    }
    read
}

/// The sentence of a row that is not a session's, in the window's language. The words of people
/// and agents in it stay; `item.who` is the name core put into the sentence.
pub fn said_row(item: &mut Item) {
    let s = item.sentence.as_str();
    let who = item.who.as_str();
    let said = match item.source {
        "confirmation" => s
            .strip_prefix(&format!("{who} waits for your confirmation: "))
            .map(|what| t!("popups-inbox-waits-confirm", name = who, what = what)),
        "review" => s
            .strip_suffix(" waits for your review")
            .map(|of| t!("popups-inbox-waits-review", item = said_item(of))),
        "assigned" => s.strip_prefix(&format!("{who} assigned you ")).map(|of| {
            t!(
                "popups-inbox-assigned-row",
                name = who,
                item = said_item(of)
            )
        }),
        "question" => s
            .strip_prefix("Question: ")
            .map(|text| t!("popups-inbox-question", text = text)),
        "handoff" => s
            .strip_prefix("Handoff: ")
            .map(|text| t!("popups-inbox-handoff", text = text)),
        "escalation" => s
            .strip_prefix("Escalation: ")
            .map(|text| t!("popups-inbox-escalation", text = text)),
        "decision" => s
            .strip_prefix("Decision: ")
            .map(|text| t!("popups-inbox-decision", text = text)),
        _ => None,
    };
    if let Some(said) = said {
        item.sentence = said;
    }
}

/// A work item's words, `<key> <title> · <state>`, with the state in the window's language.
fn said_item(words: &str) -> String {
    use ferris_idea_core::tickets::State;
    let states = [
        State::Proposed,
        State::Ready,
        State::Assigned,
        State::InProgress,
        State::InReview,
        State::Done,
        State::Blocked,
        State::Failed,
        State::Cancelled,
    ];
    words
        .rsplit_once(" · ")
        .and_then(|(of, name)| {
            let state = states.into_iter().find(|s| s.to_string() == name)?;
            Some(format!("{of} · {}", crate::tickets_words::state(state)))
        })
        .unwrap_or_else(|| words.to_owned())
}

/// One drawn row.
#[derive(Clone)]
enum Row {
    Heading(Group, usize),
    Item(Item),
    Dismissed(usize),
    Restorable(Item),
}

/// The inbox's editor-area view.
pub struct InboxView {
    root: PathBuf,
    grant: Option<PathBuf>,
    inbox: Inbox,
    read_once: bool,
    reading: bool,
    show_dismissed: bool,
    selected: usize,
    note: Option<String>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    _tick: gpui::Task<()>,
}

impl EventEmitter<InboxEvent> for InboxView {}

impl InboxView {
    /// The inbox of the workspace at `root`; reads at once and every five seconds while it lives.
    pub fn new(root: PathBuf, cx: &mut Context<Self>) -> Self {
        let tick = cx.spawn(async move |this, cx| {
            loop {
                if this.update(cx, |v, cx| v.refresh(cx)).is_err() {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_secs(inbox::READ_EVERY))
                    .await;
            }
        });
        InboxView {
            root,
            grant: grant_file(cx),
            inbox: Inbox::default(),
            read_once: false,
            reading: false,
            show_dismissed: false,
            selected: 0,
            note: None,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            _tick: tick,
        }
    }

    /// Its focus.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The inbox as last read.
    pub fn inbox(&self) -> &Inbox {
        &self.inbox
    }

    /// Whether a read has finished.
    pub fn read_once(&self) -> bool {
        self.read_once
    }

    /// Reads the sources again in the background.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.reading {
            return;
        }
        self.reading = true;
        let (root, grant) = (self.root.clone(), self.grant.clone());
        let task = cx.background_executor().spawn(async move {
            let read = read(&root, grant.as_deref());
            if read.problems.is_empty() {
                inbox::prune_marks(&root, &read, sessions::unix_now());
            }
            read
        });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |v, cx| {
                v.reading = false;
                v.read_once = true;
                v.inbox = read;
                cx.emit(InboxEvent::Count(v.inbox.open_count()));
                v.selected = v.selected.min(v.rows().len().saturating_sub(1));
                cx.notify();
            });
        })
        .detach();
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for (g, items) in &self.inbox.groups {
            rows.push(Row::Heading(*g, items.len()));
            rows.extend(items.iter().cloned().map(Row::Item));
        }
        if !self.inbox.dismissed.is_empty() {
            rows.push(Row::Dismissed(self.inbox.dismissed.len()));
            if self.show_dismissed {
                rows.extend(self.inbox.dismissed.iter().cloned().map(Row::Restorable));
            }
        }
        rows
    }

    /// Opens item `id` (behaviour 61): marks it seen (not a Decide now item) and shows its target.
    pub fn open_item(&mut self, id: &str, cx: &mut Context<Self>) {
        match inbox::open(&self.root, &self.inbox, id, sessions::unix_now()) {
            Ok(target) => {
                self.note = None;
                cx.emit(InboxEvent::Open(target));
                self.refresh(cx);
            }
            Err(e) => self.note = Some(e),
        }
        cx.notify();
    }

    /// Dismisses item `id` (behaviour 65); refused for Decide now.
    pub fn dismiss_item(&mut self, id: &str, cx: &mut Context<Self>) {
        match inbox::dismiss(&self.root, &self.inbox, id, sessions::unix_now()) {
            Ok(()) => {
                self.note = None;
                self.refresh(cx);
            }
            Err(e) => self.note = Some(e),
        }
        cx.notify();
    }

    /// Brings dismissed item `id` back.
    pub fn restore_item(&mut self, id: &str, cx: &mut Context<Self>) {
        match inbox::restore(&self.root, id) {
            Ok(()) => self.refresh(cx),
            Err(e) => self.note = Some(e),
        }
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let rows = self.rows();
        let k = &event.keystroke;
        match k.key.as_str() {
            "down" => self.selected = (self.selected + 1).min(rows.len().saturating_sub(1)),
            "up" => self.selected = self.selected.saturating_sub(1),
            "escape" => cx.emit(InboxEvent::Close),
            "enter" | "backspace" => match (rows.get(self.selected), k.key.as_str()) {
                (Some(Row::Item(i)), "enter") => self.open_item(&i.id.clone(), cx),
                (Some(Row::Item(i)), _) => self.dismiss_item(&i.id.clone(), cx),
                (Some(Row::Restorable(i)), "enter") => self.restore_item(&i.id.clone(), cx),
                (Some(Row::Dismissed(_)), "enter") => self.show_dismissed = !self.show_dismissed,
                _ => return,
            },
            _ => return,
        }
        self.scroll
            .scroll_to_item(self.selected, gpui::ScrollStrategy::Center);
        cx.stop_propagation();
        cx.notify();
    }

    /// One item's row: icon, who and role, the sentence, age and target; Dismiss or Restore.
    fn item_row(
        item: &Item,
        dismissed: bool,
        on: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let say = Say {
            now: sessions::unix_now(),
            offset: crate::git_log_model::local_offset_cached(),
            mask: &mask,
        };
        let who = match &item.role {
            Some(r) => format!("{} ({r})", item.who),
            None => item.who.clone(),
        };
        let icon = if item.icon.contains('/') {
            item.icon.to_owned()
        } else {
            format!("ferris-idea/{}", item.icon)
        };
        let id = item.id.clone();
        let (open_id, act_id) = (id.clone(), id.clone());
        let can_dismiss = item.group.dismissable() && !dismissed;
        div()
            .id(gpui::SharedString::from(format!("inbox-row-{id}")))
            .w_full()
            .h(px(ROW))
            .px_3()
            .flex()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .when(on, |d| d.bg(c(p.tree_selection)))
            .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
            .relative()
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(format!("{who}: {}", item.sentence))
                    .test_id(format!("inbox-row-{id}"))
                    .selected(on)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .child(div().flex_none().child(crate::icon_images::icon(&icon)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .when(!item.seen, |d| d.font_weight(FontWeight::SEMIBOLD))
                            .child(item.sentence.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(c(p.ui_dim))
                            .child(format!(
                                "{who} · {} · {}",
                                sessions::age(item.since, say.now, say.offset),
                                item.target.label()
                            )),
                    ),
            )
            .when(can_dismiss || dismissed, |d| {
                let (label, test) = if dismissed {
                    (t!("popups-restore"), format!("inbox-restore-{id}"))
                } else {
                    (t!("popups-dismiss"), format!("inbox-dismiss-{id}"))
                };
                d.child(
                    crate::metrics::button(
                        gpui::SharedString::from(test.clone()),
                        label.clone(),
                        false,
                    )
                    .flex_none()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(label)
                            .test_id(test)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(
                        move |this, _: &gpui::ClickEvent, _, cx| {
                            cx.stop_propagation();
                            if dismissed {
                                this.restore_item(&act_id, cx);
                            } else {
                                this.dismiss_item(&act_id, cx);
                            }
                        },
                    )),
                )
            })
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                if !dismissed {
                    this.open_item(&open_id, cx);
                }
            }))
            .into_any_element()
    }

    fn heading(text: String, test_id: String, on: bool) -> gpui::Stateful<gpui::Div> {
        let p = Palette::current();
        div()
            .id(gpui::SharedString::from(test_id.clone()))
            .w_full()
            .h(px(ROW))
            .px_3()
            .pb_1()
            .flex()
            .items_end()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c(p.ui_dim))
            .when(on, |d| d.bg(c(p.tree_selection)))
            .relative()
            .semantics(
                Semantics::new(Role::Heading)
                    .name(text.clone())
                    .test_id(test_id),
            )
            .child(text)
    }
}

impl Render for InboxView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let rows = self.rows();
        let selected = self.selected;
        let open = self.inbox.open_count();
        let header = div()
            .flex_none()
            .min_h(px(32.))
            .px_3()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(c(p.separator))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .relative()
                    .semantics(
                        Semantics::new(Role::Heading)
                            .name(t!("popups-inbox-count", open = open))
                            .test_id("inbox-title"),
                    )
                    .child(t!("popups-inbox-count", open = open)),
            )
            .child(div().flex_1())
            .child(
                crate::metrics::button("inbox-close", t!("popups-close"), false)
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(t!("popups-close-inbox"))
                            .test_id("inbox-close")
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(
                        cx.listener(|_, _: &gpui::ClickEvent, _, cx| cx.emit(InboxEvent::Close)),
                    ),
            );
        let notes: Vec<String> = self
            .note
            .iter()
            .cloned()
            .chain(self.inbox.problems.iter().cloned())
            .collect();
        let body = if rows.is_empty() {
            div()
                .p_3()
                .text_color(c(p.ui_dim))
                .relative()
                .semantics(
                    Semantics::new(Role::Status)
                        .name(t!("popups-nothing-waits"))
                        .test_id("inbox-empty"),
                )
                .child(if self.read_once {
                    t!("popups-nothing-waits")
                } else {
                    t!("popups-reading")
                })
                .into_any_element()
        } else {
            uniform_list(
                "inbox-rows",
                rows.len(),
                cx.processor(move |this, range: Range<usize>, _, cx| {
                    range
                        .map(|i| {
                            let on = i == selected;
                            match &rows[i] {
                                Row::Heading(g, n) => Self::heading(
                                    format!("{} ({n})", group_title(*g)),
                                    format!("inbox-group-{}", g.name()),
                                    on,
                                )
                                .into_any_element(),
                                Row::Item(item) => Self::item_row(item, false, on, cx),
                                Row::Restorable(item) => Self::item_row(item, true, on, cx),
                                Row::Dismissed(n) => {
                                    let shown = this.show_dismissed;
                                    Self::heading(
                                        t!(
                                            "popups-dismissed",
                                            mark = if shown { "▾" } else { "▸" },
                                            n = *n
                                        ),
                                        "inbox-dismissed".into(),
                                        on,
                                    )
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                        this.show_dismissed = !this.show_dismissed;
                                        cx.notify();
                                    }))
                                    .into_any_element()
                                }
                            }
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .w_full()
            .into_any_element()
        };
        div()
            .id("inbox")
            .key_context("AgentInbox")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(c(p.island))
            .relative()
            .semantics(
                Semantics::new(Role::List)
                    .name(t!("popups-inbox"))
                    .test_id("inbox"),
            )
            .child(header)
            .children(notes.into_iter().map(|n| {
                div()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child(n)
            }))
            .child(body)
    }
}

/// The title of `group` in the window's language; the MCP tool keeps the English.
fn group_title(group: Group) -> String {
    match group {
        Group::DecideNow => t!("popups-inbox-decide"),
        Group::MessagesToYou => t!("popups-inbox-messages"),
        Group::ToReview => t!("popups-inbox-review"),
        Group::AssignedToYou => t!("popups-inbox-assigned"),
        Group::DecisionsByAgents => t!("popups-inbox-decisions"),
    }
}
