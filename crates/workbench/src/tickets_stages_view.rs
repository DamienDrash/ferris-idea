//! Stages… and reordering on the Kanban board of the Tickets tool window (`SPEC-0352` v7
//! behaviours 91–96): a row per stage with its name, first and last state and limit, checked by
//! [`ferris_idea_core::tickets::stages::check`] before it is kept; and a card dropped on another
//! card of its column takes a rank between its new neighbours as the person.

use crate::tickets_words as words;
use ferris_idea_core::tickets::board::{Board, View, WIP_MAX};
use ferris_idea_core::tickets::stages::{STAGE_STATES, STAGES_MAX, Stage};
use ferris_idea_core::tickets::{Ticket, rank};
use ferris_idea_i18n::t;
use gpui::{AnyElement, Context, Entity, Window, div, prelude::*, px};

use super::TicketsToolView;
use super::plan::panel;
use crate::editor_view::EditorView;
use crate::palette::Palette;
use crate::semantics::{Annotated, Effect, Role, Semantics};
use crate::tickets_edit::Edit;
use crate::workbench_view::c;

/// One row of Stages…: the name field, the first and last state as indexes of
/// [`STAGE_STATES`], and the limit (0 is none).
pub(super) struct StageRow {
    name: Entity<EditorView>,
    first: usize,
    last: usize,
    wip: u32,
}

impl TicketsToolView {
    /// Stages…: a row per stage of the settings (behaviour 93).
    pub fn open_stages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let stages = self.model.board_settings().stages.clone();
        let rows = stages
            .iter()
            .map(|s| {
                let at = |st| STAGE_STATES.iter().position(|x| *x == st).unwrap_or(0);
                let name = cx.new(EditorView::field);
                name.update(cx, |f, cx| f.set_text(&s.name, cx));
                StageRow {
                    name,
                    first: at(s.states[0]),
                    last: at(*s.states.last().unwrap_or(&s.states[0])),
                    wip: s.wip.unwrap_or(0),
                }
            })
            .collect();
        self.stages_form = Some(rows);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Whether Stages… is open.
    pub fn stages_open(&self) -> bool {
        self.stages_form.is_some()
    }

    /// Add: a new row over one state not yet in a stage.
    pub fn add_stage_row(&mut self, cx: &mut Context<Self>) {
        let Some(rows) = self.stages_form.as_ref() else {
            return;
        };
        if rows.len() >= STAGES_MAX {
            self.note = Some(t!("tickets-stages-many", n = STAGES_MAX));
            cx.notify();
            return;
        }
        let used = |i: usize| rows.iter().any(|r| r.first <= i && i <= r.last);
        let free = (0..STAGE_STATES.len()).find(|&i| !used(i)).unwrap_or(0);
        let name = cx.new(EditorView::field);
        if let Some(rows) = self.stages_form.as_mut() {
            rows.push(StageRow {
                name,
                first: free,
                last: free,
                wip: 0,
            });
        }
        cx.notify();
    }

    /// Remove of row `i`.
    pub fn remove_stage_row(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(rows) = self.stages_form.as_mut()
            && i < rows.len()
        {
            rows.remove(i);
        }
        cx.notify();
    }

    /// Puts `text` in the name field of row `i` (checks).
    pub fn set_stage_name(&mut self, i: usize, text: &str, cx: &mut Context<Self>) {
        if let Some(r) = self.stages_form.as_ref().and_then(|rows| rows.get(i)) {
            r.name.update(cx, |f, cx| f.set_text(text, cx));
        }
    }

    /// ‹ or › of row `i`'s first or last state.
    pub fn step_stage_state(&mut self, i: usize, last: bool, up: bool, cx: &mut Context<Self>) {
        if let Some(r) = self.stages_form.as_mut().and_then(|rows| rows.get_mut(i)) {
            let at = if last { &mut r.last } else { &mut r.first };
            *at = if up {
                (*at + 1).min(STAGE_STATES.len() - 1)
            } else {
                at.saturating_sub(1)
            };
        }
        cx.notify();
    }

    /// − and + of row `i`'s limit, 0 (none) to 99.
    pub fn step_stage_wip(&mut self, i: usize, up: bool, cx: &mut Context<Self>) {
        if let Some(r) = self.stages_form.as_mut().and_then(|rows| rows.get_mut(i)) {
            r.wip = if up {
                (r.wip + 1).min(WIP_MAX)
            } else {
                r.wip.saturating_sub(1)
            };
        }
        cx.notify();
    }

    /// Save of Stages…: checked with the rules of behaviour 91 first; a refused row is the note
    /// and nothing is kept.
    pub fn save_stages(&mut self, cx: &mut Context<Self>) {
        let Some(rows) = self.stages_form.as_ref() else {
            return;
        };
        let mut stages = Vec::new();
        for (n, r) in rows.iter().enumerate() {
            if r.first > r.last {
                self.note = Some(t!("tickets-stages-order", n = n + 1));
                cx.notify();
                return;
            }
            stages.push(Stage {
                name: r.name.read(cx).state.buffer.text().trim().to_owned(),
                states: STAGE_STATES[r.first..=r.last].to_vec(),
                wip: (r.wip > 0).then_some(r.wip),
            });
        }
        let mut settings = self.model.board_settings().clone();
        if let Err(e) = settings.set_stages(stages) {
            self.note = Some(e);
            cx.notify();
            return;
        }
        self.stages_form = None;
        self.note = None;
        self.change_board(|s| *s = settings, cx);
    }

    /// Cancel of Stages….
    pub fn cancel_stages(&mut self, cx: &mut Context<Self>) {
        self.stages_form = None;
        cx.notify();
    }

    /// Stages… in place of the detail (behaviour 93).
    pub(super) fn stages_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let Some(rows) = self.stages_form.as_ref() else {
            return div().into_any_element();
        };
        let lines: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let first = words::spaced(STAGE_STATES[r.first]);
                let last = words::spaced(STAGE_STATES[r.last]);
                let wip = if r.wip == 0 {
                    t!("tickets-stage-no-limit")
                } else {
                    t!("tickets-stage-limit", n = r.wip)
                };
                let mut b = |id: &str, label: &str, f: fn(&mut Self, usize, &mut Context<Self>)| {
                    Self::button(
                        format!("tickets-stage-{id}-{i}"),
                        label.into(),
                        false,
                        Effect::None,
                        cx,
                        move |this, _, cx| f(this, i, cx),
                    )
                };
                div()
                    .id(gpui::SharedString::from(format!("tickets-stage-{i}")))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .w(px(120.))
                            .child(crate::metrics::field_frame().child(r.name.clone())),
                    )
                    .child(b("first-down", "‹", |t, i, cx| {
                        t.step_stage_state(i, false, false, cx)
                    }))
                    .child(div().child(first.clone()))
                    .child(b("first-up", "›", |t, i, cx| {
                        t.step_stage_state(i, false, true, cx)
                    }))
                    .child(div().text_color(c(p.ui_dim)).child(t!("tickets-stage-to")))
                    .child(b("last-down", "‹", |t, i, cx| {
                        t.step_stage_state(i, true, false, cx)
                    }))
                    .child(div().child(last.clone()))
                    .child(b("last-up", "›", |t, i, cx| {
                        t.step_stage_state(i, true, true, cx)
                    }))
                    .child(b("wip-down", "−", |t, i, cx| {
                        t.step_stage_wip(i, false, cx)
                    }))
                    .child(div().child(wip.clone()))
                    .child(b("wip-up", "+", |t, i, cx| t.step_stage_wip(i, true, cx)))
                    .child(b("remove", &t!("common-remove"), |t, i, cx| {
                        t.remove_stage_row(i, cx)
                    }))
                    .semantics(
                        Semantics::new(Role::Group)
                            .name(t!(
                                "tickets-stage",
                                n = i + 1,
                                first = first,
                                last = last,
                                limit = wip
                            ))
                            .test_id(format!("tickets-stage-{i}")),
                    )
                    .into_any_element()
            })
            .collect();
        panel(t!("tickets-stages"))
            .id("tickets-stages")
            .m_1()
            .children(lines)
            .child(
                div()
                    .flex()
                    .gap_1()
                    .pt_1()
                    .child(Self::button(
                        "tickets-stages-add".into(),
                        t!("tickets-stages-add"),
                        false,
                        Effect::None,
                        cx,
                        |this, _, cx| this.add_stage_row(cx),
                    ))
                    .child(Self::button(
                        "tickets-stages-save".into(),
                        t!("tickets-save"),
                        false,
                        Effect::None,
                        cx,
                        |this, _, cx| this.save_stages(cx),
                    ))
                    .child(Self::button(
                        "tickets-stages-cancel".into(),
                        t!("common-cancel"),
                        false,
                        Effect::None,
                        cx,
                        |this, _, cx| this.cancel_stages(cx),
                    )),
            )
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("tickets-stages"))
                    .test_id("tickets-stages"),
            )
            .into_any_element()
    }

    /// The board the Kanban columns show: Kanban's, or Scrumban's over its iteration.
    fn shown_board(&self) -> Option<Board<'_>> {
        if self.model.board_settings().view == View::Scrumban {
            return Some(self.model.scrumban()?.ok()?.board);
        }
        self.model.board()
    }

    /// A card dropped on the card `onto` (`Board::drop_on_card`): in its own column it takes a
    /// rank above `onto` as the person (behaviour 96); on another column it moves there as a drop
    /// on the column does (behaviours 49, 92) and, in the same lane, is ranked above `onto` once
    /// its state changed.
    pub fn drop_on_card(&mut self, id: &str, onto: &str, cx: &mut Context<Self>) {
        self.drag_from = None;
        let Some(drop) = self.shown_board().and_then(|b| b.drop_on_card(id, onto)) else {
            return;
        };
        match drop.to {
            None => self.send_ranks(id, drop.ranks, cx),
            Some(to) => self.move_card(id, to, drop.ranks, cx),
        }
    }

    /// A to-do row dropped on another open row: ranks it above that row (v7 behaviour 96).
    pub fn drop_on_todo(&mut self, id: &str, onto: &str, cx: &mut Context<Self>) {
        self.drag_from = None;
        let ranks = self.model.todo().and_then(|rows| {
            let open: Vec<&Ticket> = rows.iter().filter(|r| !r.done).map(|r| r.ticket).collect();
            reorder(&open, id, onto)
        });
        if let Some(ranks) = ranks {
            self.send_ranks(id, ranks, cx);
        }
    }

    /// A card dropped on a backlog card: a backlog card is ranked above it, a card of the
    /// iteration goes back to the backlog (v7 behaviour 96, v4 behaviour 62).
    pub fn drop_on_backlog(&mut self, id: &str, onto: &str, cx: &mut Context<Self>) {
        self.drag_from = None;
        let ranks = match self.model.scrum() {
            Some(Ok(s)) => {
                let list: Vec<&Ticket> = s.backlog.iter().map(|r| r.ticket).collect();
                if list.iter().any(|t| t.item.id == id) {
                    Some(reorder(&list, id, onto))
                } else {
                    None
                }
            }
            _ => return,
        };
        match ranks {
            Some(Some(ranks)) => self.send_ranks(id, ranks, cx),
            Some(None) => {}
            None => self.plan(id, None, cx),
        }
    }

    /// Writes the rank changes of a reorder as the person and keeps the moved item selected.
    fn send_ranks(&mut self, id: &str, ranks: Vec<(String, String)>, cx: &mut Context<Self>) {
        if ranks.is_empty() {
            return;
        }
        self.model.select_id(id.to_owned());
        self.send(Edit::Rank(ranks), cx);
    }
}

/// The rank changes that put `id` above `onto` in the shown `list`; `None` when either is not in
/// it or both are the same item.
fn reorder(list: &[&Ticket], id: &str, onto: &str) -> Option<Vec<(String, String)>> {
    if id == onto {
        return None;
    }
    let moved = list.iter().find(|t| t.item.id == id).copied()?;
    let rest: Vec<&Ticket> = list.iter().copied().filter(|t| t.item.id != id).collect();
    let at = rest.iter().position(|t| t.item.id == onto)?;
    Some(rank::place(&rest, moved, at))
}
