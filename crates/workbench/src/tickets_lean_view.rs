//! The Lean board of the Tickets tool window (`SPEC-0352` v7 behaviours 101–103): the flow
//! numbers, the value stream as one line of segments, the cycle times as dots with their
//! percentiles and the Kaizen board of the `improvement` items, computed by
//! [`ferris_idea_core::tickets::lean`]. Every chart has its text as its accessible name.

use crate::tickets_words as words;
use ferris_idea_core::tickets::lean::{LEAN_DAYS, PERCENTILE_MIN, WORK};
use ferris_idea_core::tickets::{Kind, State, stages};
use ferris_idea_i18n::t;
use gpui::{AnyElement, Context, SharedString, Window, div, prelude::*, px};

use super::plan::{panel, warning};
use super::{CardDrag, TicketsToolView};
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::tickets_edit::Edit;
use crate::workbench_view::c;

/// The states of the Kaizen columns To do, Doing and Done (behaviour 101).
const KAIZEN: [&[State]; 3] = [
    &[
        State::Proposed,
        State::Ready,
        State::Assigned,
        State::Blocked,
    ],
    &WORK,
    &[State::Done],
];
/// Pixels per day of a value stream segment, and the chart heights.
const STREAM_DAY: f32 = 24.;
const DOTS_W: f32 = 420.;
const DOTS_H: f32 = 96.;

/// Days with two decimals, or "–".
fn days(v: Option<f64>) -> String {
    v.map_or_else(|| "–".to_owned(), |v| format!("{v:.2}"))
}

impl TicketsToolView {
    /// The Lean board's period, 14, 30 or 90 days (behaviour 101).
    pub fn set_lean_days(&mut self, days: u32, cx: &mut Context<Self>) {
        self.change_board(|s| drop(s.set_lean_days(days)), cx);
    }

    /// New improvement: the New form with the kind set (behaviour 101).
    pub fn new_improvement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_ticket(window, cx);
        self.set_form_kind(Kind::Improvement, cx);
    }

    /// A Kaizen card dropped on column `column`: the first state of it the table allows, as on
    /// the Kanban board (behaviour 102).
    pub fn drop_kaizen(&mut self, id: &str, column: usize, cx: &mut Context<Self>) {
        let Some(t) = self.model.ticket(id) else {
            return;
        };
        match stages::target(t, KAIZEN[column.min(2)]) {
            Err(why) if why.is_empty() => {}
            Err(why) => {
                self.note = Some(why);
                cx.notify();
            }
            Ok(to) => {
                self.model.select_id(id.to_owned());
                self.send(
                    Edit::Move {
                        id: id.to_owned(),
                        to,
                    },
                    cx,
                );
            }
        }
    }

    /// The Lean board (behaviours 101–103).
    pub(super) fn lean_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let Some(l) = self.model.lean() else {
            return div().into_any_element();
        };
        let period = self.model.board_settings().lean_days;
        let mut bar: Vec<AnyElement> = LEAN_DAYS
            .iter()
            .map(|&d| {
                Self::button(
                    format!("tickets-lean-days-{d}"),
                    t!("tickets-days", n = d),
                    d == period,
                    Effect::None,
                    cx,
                    move |this, _, cx| this.set_lean_days(d, cx),
                )
            })
            .collect();
        bar.push(Self::button(
            "tickets-lean-new".into(),
            t!("tickets-lean-new"),
            false,
            Effect::None,
            cx,
            |this, window, cx| this.new_improvement(window, cx),
        ));

        // Flow, as the cockpit's flow tile counts it.
        let f = &l.flow;
        let mut lines = vec![
            t!(
                "tickets-lean-throughput",
                n = f.throughput,
                rate = format!("{:.2}", f.throughput_per_week)
            ),
            t!(
                "tickets-lean-lead",
                median = days(f.lead_time_median.map(|s| s as f64 / 86_400.0)),
                high = days(l.lead_p85)
            ),
            t!(
                "tickets-lean-cycle",
                median = days(l.cycle_p50),
                high = days(l.cycle_p85)
            ),
            t!(
                "tickets-lean-wip",
                wip = f.wip.len(),
                blocked = f.blocked.len()
            ),
            t!("tickets-lean-efficiency", share = days(f.flow_efficiency)),
        ];
        if l.unverified > 0 {
            lines.push(t!("tickets-lean-unverified", n = l.unverified));
        }
        let flow = panel(t!("tickets-lean-flow", n = period))
            .id("tickets-lean-flow")
            .children(
                lines
                    .iter()
                    .map(|t| div().px_1().child(t.clone()).into_any_element()),
            )
            .semantics(
                Semantics::new(Role::Group)
                    .name(lines.join("; "))
                    .test_id("tickets-lean-flow"),
            );

        // The value stream: work above the line, wait below it.
        let stream_text = l
            .value_stream
            .iter()
            .map(|s| {
                let days = format!("{:.2}", s.mean_days);
                let state = words::state(s.state);
                if s.kind == "work" {
                    t!("tickets-lean-work", state = state, days = days)
                } else {
                    t!("tickets-lean-wait", state = state, days = days)
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let efficiency = l.efficiency.map_or_else(
            || t!("tickets-lean-none"),
            |e| t!("tickets-lean-share", share = format!("{e:.2}")),
        );
        let segments: Vec<AnyElement> = l
            .value_stream
            .iter()
            .filter(|s| s.mean_days > 0.0)
            .map(|s| {
                let work = s.kind == "work";
                let w = (s.mean_days as f32 * STREAM_DAY).max(2.);
                div()
                    .w(px(w))
                    .h(px(36.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(18.))
                            .when(work, |d| d.bg(c(p.status_text(Status::Success)))),
                    )
                    .child(
                        div()
                            .h(px(18.))
                            .when(!work, |d| d.bg(c(p.status_text(Status::Warning)))),
                    )
                    .into_any_element()
            })
            .collect();
        let stream = panel(t!("tickets-lean-stream", share = &efficiency))
            .id("tickets-lean-stream")
            .child(div().px_1().flex().gap(px(1.)).children(segments))
            .child(
                div()
                    .px_1()
                    .text_color(c(p.ui_dim))
                    .whitespace_normal()
                    .child(stream_text.clone()),
            )
            .semantics(
                Semantics::new(Role::Image)
                    .name(t!(
                        "tickets-lean-stream-text",
                        states = stream_text,
                        share = efficiency
                    ))
                    .test_id("tickets-lean-stream"),
            );

        // Cycle times: a dot per finished item over its day, the percentiles as lines.
        let today = self.model.today();
        let start = today.0 - i64::from(period);
        let max = l.cycle_times.iter().map(|c| c.days).fold(1.0_f64, f64::max);
        let y = |d: f64| DOTS_H - (d / max) as f32 * (DOTS_H - 6.);
        let selected = self.model.selected().map(|t| t.item.id.clone());
        let mut plot: Vec<AnyElement> = [(l.cycle_p50, "50th"), (l.cycle_p85, "85th")]
            .into_iter()
            .filter_map(|(v, _)| v)
            .map(|v| {
                div()
                    .absolute()
                    .left_0()
                    .top(px(y(v)))
                    .w(px(DOTS_W))
                    .h(px(1.))
                    .bg(c(p.ui_dim))
                    .into_any_element()
            })
            .collect();
        for ct in &l.cycle_times {
            let x = (ct.finished.0 - start) as f32 / period as f32 * (DOTS_W - 6.);
            let id = ct.ticket.item.id.clone();
            let on = selected.as_deref() == Some(id.as_str());
            let name = t!(
                "tickets-lean-finished",
                key = &ct.key,
                day = ct.finished.to_string(),
                days = format!("{:.2}", ct.days)
            );
            plot.push(
                div()
                    .id(SharedString::from(format!("tickets-lean-dot-{}", ct.key)))
                    .absolute()
                    .left(px(x.max(0.)))
                    .top(px(y(ct.days) - 3.))
                    .size(px(6.))
                    .rounded(px(3.))
                    .bg(c(if on { p.error_text } else { p.ui_muted }))
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(name)
                            .test_id(format!("tickets-lean-dot-{}", ct.key))
                            .selected(on)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        this.select_item(&id, cx);
                    }))
                    .into_any_element(),
            );
        }
        let n = l.cycle_times.len();
        let cycle_line = if n < PERCENTILE_MIN {
            t!("tickets-lean-few", n = n, needed = PERCENTILE_MIN)
        } else {
            t!(
                "tickets-lean-percentiles",
                n = n,
                median = days(l.cycle_p50),
                high = days(l.cycle_p85)
            )
        };
        let cycles = panel(t!("tickets-lean-cycles"))
            .id("tickets-lean-cycles")
            .child(div().relative().w(px(DOTS_W)).h(px(DOTS_H)).children(plot))
            .child(if n < PERCENTILE_MIN {
                warning(cycle_line.clone())
            } else {
                div()
                    .px_1()
                    .text_color(c(p.ui_dim))
                    .child(cycle_line.clone())
            })
            .semantics(
                Semantics::new(Role::Group)
                    .name(cycle_line)
                    .test_id("tickets-lean-cycles"),
            );

        // Kaizen: the improvement items in To do, Doing and Done.
        let columns: Vec<AnyElement> =
            l.kaizen
                .iter()
                .enumerate()
                .map(|(i, (name, cards))| {
                    let test = format!("tickets-kaizen-{}", name.to_lowercase().replace(' ', "-"));
                    let name = match i {
                        0 => t!("tickets-kaizen-todo"),
                        1 => t!("tickets-kaizen-doing"),
                        _ => t!("tickets-kaizen-done"),
                    };
                    panel(format!("{name}  {}", cards.len()))
                        .id(SharedString::from(test.clone()))
                        .w(px(190.))
                        .flex_none()
                        .drag_over::<CardDrag>(move |st, _, _, _| st.bg(c(p.tree_hover)))
                        .on_drop(cx.listener(move |this, d: &CardDrag, _, cx| {
                            this.drop_kaizen(&d.id, i, cx)
                        }))
                        .children(cards.iter().map(|t| self.plan_card(t, None, cx)))
                        .semantics(
                            Semantics::new(Role::Group)
                                .name(t!("tickets-kaizen-column", column = name))
                                .test_id(test),
                        )
                        .into_any_element()
                })
                .collect();
        let kaizen = panel(t!("tickets-kaizen"))
            .id("tickets-kaizen")
            .child(div().flex().gap_1().children(columns));

        div()
            .id("tickets-lean")
            .size_full()
            .overflow_scroll()
            .p_1()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .items_center()
                    .children(bar),
            )
            .child(flow)
            .child(stream)
            .child(cycles)
            .child(kaizen)
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("tickets-lean"))
                    .test_id("tickets-lean"),
            )
            .into_any_element()
    }
}
