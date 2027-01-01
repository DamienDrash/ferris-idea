//! The Flow board of the Tickets tool window (`SPEC-0352` v6 behaviours 82 and 83): the cumulative
//! flow diagram computed by [`ferris_idea_core::tickets::cfd`] from the store as read, a column per
//! day stacked by state. States keep no colours of their own: the bands are steps of the accent
//! colour by position, a legend names them, each day's tooltip and the chart's description give the
//! counts.

use crate::tickets_words as words;
use ferris_idea_core::tickets::board::FLOW_DAYS;
use ferris_idea_core::tickets::cfd::Cfd;
use ferris_idea_i18n::t;
use ferris_idea_ui::tooltip::Tip;
use gpui::{AnyElement, Context, Hsla, SharedString, div, prelude::*, px};

use super::TicketsToolView;
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::tips::Tipped;
use crate::workbench_view::c;

/// The height of the diagram.
const HEIGHT: f32 = 160.;

/// The shade of the band at `index` of `bands`: the accent colour from full to a quarter.
fn shade(index: usize, bands: usize) -> Hsla {
    let p = Palette::current();
    let step = 0.75 / bands.saturating_sub(1).max(1) as f32;
    c(p.accent).opacity(1. - step * index as f32)
}

/// The counts of one day as text: "proposed 2, ready 1".
fn day_text(f: &Cfd, counts: &[usize]) -> String {
    f.states
        .iter()
        .zip(counts)
        .map(|(s, n)| format!("{} {n}", words::state(*s)))
        .collect::<Vec<_>>()
        .join(", ")
}

impl TicketsToolView {
    /// The Flow board: the period choice, the diagram, its legend and the last day's counts.
    pub(super) fn flow_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let Some(f) = self.model.flow() else {
            return div().into_any_element();
        };
        let period = self.model.board_settings().flow_days;
        let periods: Vec<AnyElement> = FLOW_DAYS
            .iter()
            .map(|&d| {
                let on = d == period;
                let id = format!("tickets-flow-days-{d}");
                div()
                    .id(SharedString::from(id.clone()))
                    .h(px(22.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .rounded(px(4.))
                    .text_color(c(p.ui_muted))
                    .when(on, |d| d.bg(c(p.tree_selection)))
                    .hover(|s| s.bg(c(p.toolbar_hover)))
                    .child(t!("tickets-days", n = d))
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(t!("tickets-days", n = d))
                            .test_id(id)
                            .selected(on)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        this.set_flow_days(d, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        let bands = f.states.len();
        let max = f
            .days
            .iter()
            .map(|d| d.counts.iter().sum::<usize>())
            .max()
            .unwrap_or(0)
            .max(1);
        let width = match f.days.len() {
            0..=14 => 16.,
            15..=30 => 10.,
            _ => 5.,
        };
        let columns: Vec<AnyElement> =
            f.days
                .iter()
                .map(|d| {
                    let text = format!("{}: {}", d.day, day_text(&f, &d.counts));
                    let id = format!("tickets-flow-{}", d.day);
                    div()
                        .id(SharedString::from(id.clone()))
                        .w(px(width))
                        .h_full()
                        .flex()
                        .flex_col()
                        .justify_end()
                        .children(d.counts.iter().enumerate().filter(|(_, n)| **n > 0).map(
                            |(i, n)| {
                                div()
                                    .w_full()
                                    .h(px(*n as f32 / max as f32 * HEIGHT))
                                    .bg(shade(i, bands))
                            },
                        ))
                        .tip_text(
                            id,
                            Tip {
                                title: text,
                                shortcut: String::new(),
                                details: Vec::new(),
                            },
                        )
                        .into_any_element()
                })
                .collect();
        let description = f
            .days
            .iter()
            .map(|d| format!("{}: {}", d.day, day_text(&f, &d.counts)))
            .collect::<Vec<_>>()
            .join("; ");
        let chart = div()
            .id("tickets-flow-chart")
            .h(px(HEIGHT))
            .flex()
            .items_end()
            .gap(px(1.))
            .border_b_1()
            .border_color(c(p.separator))
            .children(columns)
            .semantics(
                Semantics::new(Role::Image)
                    .name(t!("tickets-flow-chart"))
                    .description(description)
                    .test_id("tickets-flow-chart"),
            );
        let legend: Vec<AnyElement> = f
            .states
            .iter()
            .enumerate()
            .map(|(i, s)| {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().w(px(10.)).h(px(10.)).bg(shade(i, bands)))
                    .child(words::state(*s))
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(t!(
                                "tickets-flow-band",
                                n = i + 1,
                                all = bands,
                                state = words::state(*s)
                            ))
                            .test_id(format!("tickets-flow-legend-{s}")),
                    )
                    .into_any_element()
            })
            .collect();
        let last = f
            .last()
            .into_iter()
            .map(|(s, n)| format!("{} {n}", words::state(s)))
            .collect::<Vec<_>>()
            .join(" · ");
        let first = f
            .days
            .first()
            .map(|d| d.day.to_string())
            .unwrap_or_default();
        div()
            .id("tickets-flow")
            .size_full()
            .overflow_scroll()
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(div().text_color(c(p.ui_muted)).child(t!(
                        "tickets-flow-range",
                        first = first,
                        last = self.model.today().to_string()
                    )))
                    .children(periods),
            )
            .child(chart)
            .child(div().flex().flex_wrap().gap_2().children(legend))
            .child(
                div()
                    .id("tickets-flow-last")
                    .text_color(c(p.ui_muted))
                    .child(t!("tickets-flow-today", counts = last)),
            )
            .child(
                div()
                    .id("tickets-flow-done")
                    .text_color(c(p.ui_muted))
                    .child(t!("tickets-flow-done", n = f.done_in_period)),
            )
            .when(f.unverified > 0, |d| {
                d.child(
                    div()
                        .text_color(c(p.status_text(Status::Warning)))
                        .child(t!("tickets-flow-unverified", n = f.unverified)),
                )
            })
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("tickets-flow"))
                    .test_id("tickets-flow"),
            )
            .into_any_element()
    }
}
