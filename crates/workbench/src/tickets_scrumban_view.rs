//! The Scrumban board of the Tickets tool window (`SPEC-0352` v7 behaviours 98–100): computed by
//! [`ferris_idea_core::tickets::scrumban`] and drawn as the Kanban board with a Backlog column on
//! its left. A drop carries only the item's id; every change is written as the person.

use ferris_idea_core::tickets::State;
use ferris_idea_core::tickets::board::WIP_MAX;
use ferris_idea_core::tickets::scrumban;
use ferris_idea_i18n::t;
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::plan::{panel, warning};
use super::{CardDrag, TicketsToolView};
use crate::palette::Palette;
use crate::semantics::{Annotated, Effect, Role, Semantics};
use crate::tickets_edit::Edit;
use crate::workbench_view::c;

impl TicketsToolView {
    /// Scrumban over one iteration or, with `all`, over every item (behaviour 98).
    pub fn choose_all_items(&mut self, all: bool, cx: &mut Context<Self>) {
        self.model.set_all_items(all);
        cx.notify();
    }

    /// − and + of the planning trigger: one lower or higher, 0 to 99 (behaviour 100).
    pub fn step_ready_trigger(&mut self, up: bool, cx: &mut Context<Self>) {
        let now = self.model.board_settings().ready_trigger;
        let next = if up {
            (now + 1).min(WIP_MAX)
        } else {
            now.saturating_sub(1)
        };
        self.change_board(|s| drop(s.set_ready_trigger(next)), cx);
    }

    /// A card from Scrumban's backlog dropped on the column of `to`: its iteration becomes the
    /// shown one and its state follows the table; a refused state still sets the iteration and
    /// the note names why (behaviour 99). `false` when the drop is no pull.
    pub(super) fn pull(&mut self, id: &str, to: State, cx: &mut Context<Self>) -> bool {
        if self.model.board_settings().view != ferris_idea_core::tickets::board::View::Scrumban {
            return false;
        }
        let (change, refused) = {
            let Some(Ok(s)) = self.model.scrumban() else {
                return false;
            };
            let Some(it) = s.iteration else {
                return false;
            };
            let Some(t) = s.backlog.iter().find(|t| t.item.id == id) else {
                return false;
            };
            scrumban::pull(t, &it.name, to, self.model.board_settings())
        };
        if self.busy {
            return true;
        }
        self.model.select_id(id.to_owned());
        self.send(
            Edit::Change {
                id: id.to_owned(),
                change: Box::new(change),
            },
            cx,
        );
        self.after_write = refused;
        true
    }

    /// The Scrumban board: the iteration choice, its days left and the planning trigger above
    /// the Backlog column beside the Kanban columns (behaviours 98–100).
    pub(super) fn scrumban_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let s = match self.model.scrumban() {
            Some(Ok(s)) => s,
            Some(Err(e)) => return warning(e).into_any_element(),
            None => return div().into_any_element(),
        };
        let mut bar: Vec<AnyElement> = self
            .model
            .iterations()
            .iter()
            .map(|i| {
                let name = i.name.clone();
                let on = s.iteration.is_some_and(|c| c.name == i.name);
                Self::button(
                    format!("tickets-scrumban-iteration-{}", i.name),
                    i.name.clone(),
                    on,
                    Effect::None,
                    cx,
                    move |this, _, cx| {
                        this.model.set_all_items(false);
                        this.choose_iteration(Some(name.clone()), cx)
                    },
                )
            })
            .collect();
        bar.push(Self::button(
            "tickets-scrumban-all".into(),
            t!("tickets-scrumban-all"),
            s.all,
            Effect::None,
            cx,
            |this, _, cx| this.choose_all_items(true, cx),
        ));
        let left = match (s.iteration, s.days_left) {
            (Some(_), Some(n)) => t!("tickets-days-left", n = n),
            (Some(_), None) => t!("tickets-ended"),
            (None, _) if s.all => String::new(),
            (None, _) => t!("tickets-scrumban-none"),
        };
        bar.push(
            div()
                .id("tickets-scrumban-days")
                .px_1()
                .text_color(c(p.ui_dim))
                .child(left.clone())
                .semantics(
                    Semantics::new(Role::Label)
                        .name(left)
                        .test_id("tickets-scrumban-days"),
                )
                .into_any_element(),
        );
        let trigger = self.model.board_settings().ready_trigger;
        let trigger_line = if trigger == 0 {
            t!("tickets-trigger-off")
        } else {
            t!("tickets-trigger", n = trigger)
        };
        bar.push(
            div()
                .id("tickets-ready-trigger")
                .px_1()
                .text_color(c(p.ui_muted))
                .child(trigger_line.clone())
                .semantics(
                    Semantics::new(Role::Label)
                        .name(trigger_line)
                        .test_id("tickets-ready-trigger"),
                )
                .into_any_element(),
        );
        for (up, id, label) in [
            (false, "tickets-ready-trigger-down", "−"),
            (true, "tickets-ready-trigger-up", "+"),
        ] {
            bar.push(Self::button(
                id.into(),
                label.into(),
                false,
                Effect::None,
                cx,
                move |this, _, cx| this.step_ready_trigger(up, cx),
            ));
        }
        let backlog = (!s.all).then(|| {
            let cards: Vec<AnyElement> = s
                .backlog
                .iter()
                .map(|t| self.plan_card(t, None, cx))
                .collect();
            panel(t!("tickets-backlog-count", n = s.backlog.len()))
                .id("tickets-scrumban-backlog")
                .w(px(190.))
                .flex_none()
                .drag_over::<CardDrag>(move |st, _, _, _| st.bg(c(p.tree_hover)))
                .on_drop(cx.listener(|this, d: &CardDrag, _, cx| {
                    this.drag_from = None;
                    this.plan(&d.id, None, cx)
                }))
                .children(cards)
                .semantics(
                    Semantics::new(Role::Group)
                        .name(t!("tickets-backlog"))
                        .test_id("tickets-scrumban-backlog"),
                )
        });
        let columns = self.columns_view(&s.board, s.planning_due, cx);
        div()
            .id("tickets-scrumban")
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .p_1()
                    .children(bar),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap_1()
                    .children(backlog)
                    .child(div().flex_1().min_w_0().h_full().child(columns)),
            )
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("tickets-scrumban"))
                    .test_id("tickets-scrumban"),
            )
            .into_any_element()
    }
}
