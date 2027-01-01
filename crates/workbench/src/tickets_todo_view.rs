//! The To do board of the Tickets tool window (`SPEC-0352` v7 behaviours 104–108): the open items
//! as one checklist in rank, due and backlog order, a line on top that adds a task ranked first,
//! and with Show timeline each row's bar of the Gantt schedule on the Gantt board's day scale.
//! Ticking writes through [`crate::tickets_edit::Edit::Tick`], which walks the transition table.

use ferris_idea_core::tickets::planning::Day;
use ferris_idea_core::tickets::todo;
use ferris_idea_i18n::t;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

use super::{CardDrag, TicketsToolView};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::tickets_edit::Edit;
use crate::workbench_view::c;

/// The width of a day on the timeline, as on the Gantt board.
const DAY: f32 = 18.;
/// The height of a row.
const ROW: f32 = 22.;
/// The width of the checklist's text beside the timeline.
const TEXT: f32 = 360.;

impl TicketsToolView {
    /// Ticks or unticks the to-do row of `id`: an open item walks to `done`, a done one reopens to
    /// `ready` (v7 behaviour 106).
    pub fn tick_todo(&mut self, id: &str, cx: &mut Context<Self>) {
        let done = self
            .model
            .todo()
            .and_then(|rows| rows.iter().find(|r| r.ticket.item.id == id).map(|r| r.done));
        let id = id.to_owned();
        match done {
            Some(true) => self.send(
                Edit::Move {
                    id,
                    to: ferris_idea_core::tickets::State::Ready,
                },
                cx,
            ),
            Some(false) => self.send(Edit::Tick { id }, cx),
            None => {}
        }
    }

    /// Puts `text` in the to-do list's add line (v7 behaviour 107).
    pub fn set_todo_input(&mut self, text: &str, cx: &mut Context<Self>) {
        self.todo_add.update(cx, |f, cx| f.set_text(text, cx));
    }

    /// Adds the add line's text as a task ranked first; an empty line writes nothing.
    pub fn add_todo(&mut self, cx: &mut Context<Self>) {
        let title = self.todo_add.read(cx).state.buffer.text();
        if title.trim().is_empty() {
            return;
        }
        let rank = self.model.todo().and_then(|rows| todo::first_rank(&rows));
        self.send(Edit::Add { title, rank }, cx);
    }

    /// Show timeline of the To do board (v7 behaviour 108).
    pub fn set_todo_timeline(&mut self, on: bool, cx: &mut Context<Self>) {
        self.change_board(|s| s.todo_timeline = on, cx);
    }

    /// The To do board: Show timeline, the add line and the checklist.
    pub(super) fn todo_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let (Some(rows), Some(sch)) = (self.model.todo(), self.model.schedule()) else {
            return div().into_any_element();
        };
        let timeline = self.model.board_settings().todo_timeline;
        let today = self.model.today();
        let bars: Vec<_> = rows
            .iter()
            .map(|r| {
                sch.bars
                    .iter()
                    .find(|b| b.ticket.item.id == r.ticket.item.id)
            })
            .collect();
        let first = bars
            .iter()
            .flatten()
            .map(|b| b.start)
            .min()
            .unwrap_or(today)
            .min(today);
        let last = bars
            .iter()
            .flatten()
            .map(|b| b.finish)
            .max()
            .unwrap_or(today)
            .max(today.plus(1));
        let days = (last.0 - first.0 + 1).clamp(1, 400);
        let x = move |d: Day| px((d.0 - first.0) as f32 * DAY);
        let selected = self.model.selected().map(|t| t.item.id.clone());
        // The chosen baseline's thin bars, as on the Gantt board (v7 behaviour 114).
        let base = self.model.chosen_baseline();
        let list: Vec<AnyElement> = rows
            .iter()
            .zip(&bars)
            .map(|(r, bar)| {
                let t = r.ticket;
                let mut name = format!("{} {}", t.key, t.item.title);
                if let Some(due) = &r.due {
                    name.push_str(&format!(", {due}"));
                }
                if let Some(a) = &t.item.assignee {
                    name.push_str(&format!(", {a}"));
                }
                let plan = match bar {
                    Some(b) if b.late_by.is_some() => t!(
                        "tickets-todo-bar-late",
                        n = b.late_by.unwrap_or(0),
                        start = b.start.to_string(),
                        end = b.finish.to_string()
                    ),
                    Some(b) => t!(
                        "tickets-todo-bar",
                        start = b.start.to_string(),
                        end = b.finish.to_string()
                    ),
                    None if sch.cycles.iter().flatten().any(|k| *k == t.key) => {
                        t!("tickets-todo-cycle")
                    }
                    None => String::new(),
                };
                let then = base.and_then(|b| b.entry(&t.item.id)).map(|e| {
                    div()
                        .absolute()
                        .left(x(e.start))
                        .top(px(19.))
                        .h(px(3.))
                        .w(px((e.finish.0 - e.start.0).max(1) as f32 * DAY))
                        .bg(c(p.ui_muted))
                });
                if let (Some(b), Some(bar)) = (base, bar) {
                    let v = b.entry(&t.item.id).map(|e| bar.finish.0 - e.finish.0);
                    name.push_str(&format!(
                        ", {}",
                        ferris_idea_core::tickets::baseline::variance_text(v)
                    ));
                }
                let on = selected.as_deref() == Some(t.item.id.as_str());
                let id = t.item.id.clone();
                let tick_id = t.item.id.clone();
                let onto = t.item.id.clone();
                let drag = CardDrag {
                    id: t.item.id.clone(),
                    title: name.clone(),
                };
                let box_id = format!("tickets-todo-tick-{}", t.key);
                let mark = bar.map(|b| {
                    let colour = if b.critical { p.error_text } else { p.accent };
                    div()
                        .absolute()
                        .left(x(b.start))
                        .top(px(4.))
                        .h(px(14.))
                        .w(px((b.finish.0 - b.start.0).max(1) as f32 * DAY))
                        .rounded(px(3.))
                        .bg(c(colour))
                });
                div()
                    .id(SharedString::from(format!("tickets-todo-{}", t.key)))
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(ROW))
                    .rounded(px(4.))
                    .when(on, |d| d.bg(c(p.tree_selection)))
                    .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .when(!r.done, |d| {
                        d.drag_over::<CardDrag>(move |st, _, _, _| st.bg(c(p.tree_hover)))
                            .on_drop(cx.listener(move |this, d: &CardDrag, _, cx| {
                                this.drop_on_todo(&d.id, &onto, cx)
                            }))
                            .on_drag(drag, |d, _, _, cx| {
                                cx.new(|_| crate::remote_view::DragGhost(d.title.clone()))
                            })
                    })
                    .child(
                        div()
                            .id(SharedString::from(box_id.clone()))
                            .flex_none()
                            .w(px(18.))
                            .child(if r.done { "☑" } else { "☐" })
                            .semantics(
                                Semantics::new(Role::CheckBox)
                                    .name(t!(
                                        "tickets-todo-done",
                                        key = &t.key,
                                        title = &t.item.title
                                    ))
                                    .test_id(box_id)
                                    .checked(r.done)
                                    .action(AxAction::Click)
                                    .effects(&[Effect::Write]),
                            )
                            .on_click(cx.listener(
                                move |this, _: &gpui::ClickEvent, window, cx| {
                                    window.focus(&this.focus, cx);
                                    this.tick_todo(&tick_id, cx);
                                },
                            )),
                    )
                    .child(
                        div()
                            .w(px(TEXT))
                            .flex_none()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .when(r.done, |d| d.text_color(c(p.ui_dim)))
                            .child(name.clone()),
                    )
                    .when(timeline, |d| {
                        d.child(
                            div()
                                .relative()
                                .flex_none()
                                .w(px(days as f32 * DAY))
                                .h_full()
                                .child(
                                    div()
                                        .absolute()
                                        .left(x(today))
                                        .top_0()
                                        .bottom_0()
                                        .w(px(1.))
                                        .bg(c(p.ui_text)),
                                )
                                .children(mark)
                                .children(then)
                                .when(bar.is_none() && !plan.is_empty(), |d| {
                                    d.child(div().text_color(c(p.ui_dim)).child(plan.clone()))
                                }),
                        )
                    })
                    .semantics(
                        Semantics::new(Role::ListItem)
                            .name(if plan.is_empty() {
                                name
                            } else {
                                format!("{name}, {plan}")
                            })
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        this.select_item(&id, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        div()
            .id("tickets-todo")
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .overflow_scroll()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .id("tickets-todo-add")
                            .w(px(TEXT))
                            .child(crate::metrics::field_frame().child(self.todo_add.clone()))
                            .semantics(
                                Semantics::new(Role::TextInput)
                                    .name(t!("tickets-todo-add"))
                                    .test_id("tickets-todo-add"),
                            ),
                    )
                    .child(self.plain_button(
                        "tickets-todo-timeline",
                        t!("tickets-todo-timeline"),
                        cx,
                        move |this, _, cx| this.set_todo_timeline(!timeline, cx),
                    )),
            )
            .children(list)
            .into_any_element()
    }
}
