//! The roadmap timeline of the Tickets tool window (`SPEC-0352` v7 behaviours 109–111): a lane of
//! milestones on top and a bar per epic filled by its progress on a scale of months or quarters,
//! computed by [`ferris_idea_core::tickets::roadmap`]. Late and critical marks are words in the
//! accessible names, not only colour (ADR-0009).

use crate::tickets_words as words;
use ferris_idea_core::tickets::board::RoadmapScale;
use ferris_idea_core::tickets::planning::Day;
use ferris_idea_core::tickets::{Kind, Ticket};
use ferris_idea_i18n::t;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

use super::TicketsToolView;
use super::plan::{panel, warning};
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// The width of the epics' names, left of the scale, and of a row.
const NAMES: f32 = 220.;
const ROW: f32 = 24.;
/// The most days the scale draws.
const SPAN_MAX: i64 = 3 * 366;

/// Pixels per day of a scale.
fn per_day(scale: RoadmapScale) -> f32 {
    match scale {
        RoadmapScale::Months => 4.,
        RoadmapScale::Quarters => 1.5,
    }
}

/// The ticks of the scale from `first` to `last`: the first day of each month or quarter with
/// its label.
fn ticks(first: Day, last: Day, scale: RoadmapScale) -> Vec<(Day, String)> {
    (first.0..=last.0)
        .map(Day)
        .filter_map(|d| {
            let s = d.to_string();
            let (y, m) = (&s[..4], s[5..7].parse::<u32>().ok()?);
            if &s[8..10] != "01" {
                return None;
            }
            match scale {
                RoadmapScale::Months => Some((d, s[..7].to_owned())),
                RoadmapScale::Quarters if m % 3 == 1 => Some((d, format!("{y} Q{}", m / 3 + 1))),
                RoadmapScale::Quarters => None,
            }
        })
        .collect()
}

impl TicketsToolView {
    /// The roadmap's scale, months or quarters (behaviour 111).
    pub fn set_roadmap_scale(&mut self, scale: RoadmapScale, cx: &mut Context<Self>) {
        self.change_board(|s| s.roadmap_scale = scale, cx);
    }

    /// The selected epic's children in the detail on the Roadmap board (behaviour 111).
    pub(super) fn epic_children(&self, t: &Ticket) -> Option<AnyElement> {
        let view = self.model.board_settings().view;
        if view != ferris_idea_core::tickets::board::View::Roadmap || t.item.kind != Kind::Epic {
            return None;
        }
        let p = Palette::current();
        let kids: Vec<String> = self
            .model
            .children(&t.item.id)
            .iter()
            .map(|k| {
                format!(
                    "{} {} [{}]",
                    k.key,
                    k.item.title,
                    words::state(k.item.state)
                )
            })
            .collect();
        let line = if kids.is_empty() {
            t!("tickets-children-none")
        } else {
            t!("tickets-children-list", list = kids.join(", "))
        };
        Some(
            div()
                .id("tickets-epic-children")
                .pt_2()
                .flex()
                .flex_col()
                .child(div().text_color(c(p.ui_dim)).child(t!("tickets-children")))
                .children(if kids.is_empty() {
                    vec![div().child(t!("common-none")).into_any_element()]
                } else {
                    kids.into_iter()
                        .map(|k| div().child(k).into_any_element())
                        .collect()
                })
                .semantics(
                    Semantics::new(Role::Group)
                        .name(line)
                        .test_id("tickets-epic-children"),
                )
                .into_any_element(),
        )
    }

    /// The roadmap timeline (behaviours 109–111).
    pub(super) fn roadmap_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let Some(r) = self.model.roadmap() else {
            return div().into_any_element();
        };
        let scale = self.model.board_settings().roadmap_scale;
        let bar: Vec<AnyElement> = [RoadmapScale::Months, RoadmapScale::Quarters]
            .into_iter()
            .map(|s| {
                let label = if s == RoadmapScale::Months {
                    t!("tickets-roadmap-months")
                } else {
                    t!("tickets-roadmap-quarters")
                };
                Self::button(
                    format!("tickets-roadmap-{}", s.name()),
                    label,
                    s == scale,
                    Effect::None,
                    cx,
                    move |this, _, cx| this.set_roadmap_scale(s, cx),
                )
            })
            .collect();
        let today = self.model.today();
        let days = r
            .epics
            .iter()
            .flat_map(|e| [e.start, e.finish])
            .chain(r.milestones.iter().map(|m| m.day))
            .flatten()
            .chain([today])
            .collect::<Vec<Day>>();
        let first = days.iter().min().copied().unwrap_or(today).plus(-7);
        let last = days.iter().max().copied().unwrap_or(today).plus(7);
        let last = Day(last.0.min(first.0 + SPAN_MAX));
        let w = per_day(scale);
        let x = |d: Day| ((d.0 - first.0).clamp(0, last.0 - first.0)) as f32 * w;
        let width = x(last) + 1.;
        let selected = self.model.selected().map(|t| t.item.id.clone());

        let scale_row = div().relative().h(px(18.)).w(px(width)).children(
            ticks(first, last, scale).into_iter().map(|(d, label)| {
                div()
                    .absolute()
                    .left(px(x(d)))
                    .top_0()
                    .text_color(c(p.ui_dim))
                    .border_l_1()
                    .border_color(c(p.separator))
                    .pl_1()
                    .child(label)
            }),
        );
        let today_line = |h: f32| {
            div()
                .absolute()
                .left(px(x(today)))
                .top_0()
                .w(px(1.))
                .h(px(h))
                .bg(c(p.error_text))
        };

        // The milestones' lane.
        let diamonds: Vec<AnyElement> = r
            .milestones
            .iter()
            .filter_map(|m| {
                let d = m.day?;

                let name = match m.late_by {
                    Some(n) => t!(
                        "tickets-milestone-late",
                        n = n,
                        key = &m.key,
                        title = &m.ticket.item.title,
                        day = d.to_string()
                    ),
                    None => t!(
                        "tickets-milestone",
                        key = &m.key,
                        title = &m.ticket.item.title,
                        day = d.to_string()
                    ),
                };
                let id = m.ticket.item.id.clone();
                Some(
                    div()
                        .id(SharedString::from(format!("tickets-milestone-{}", m.key)))
                        .absolute()
                        .left(px((x(d) - 5.).max(0.)))
                        .top(px(4.))
                        .child("◆")
                        .text_color(c(if m.late_by.is_some() {
                            p.error_text
                        } else {
                            p.ui_muted
                        }))
                        .semantics(
                            Semantics::new(Role::Button)
                                .name(name)
                                .test_id(format!("tickets-milestone-{}", m.key))
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                            window.focus(&this.focus, cx);
                            this.select_item(&id, cx);
                        }))
                        .into_any_element(),
                )
            })
            .collect();
        let lane = div()
            .flex()
            .child(
                div()
                    .w(px(NAMES))
                    .flex_none()
                    .px_1()
                    .text_color(c(p.ui_dim))
                    .child(t!("tickets-milestones")),
            )
            .child(
                div()
                    .relative()
                    .h(px(ROW))
                    .w(px(width))
                    .child(today_line(ROW))
                    .children(diamonds),
            );

        // A row per epic.
        let rows: Vec<AnyElement> = r
            .epics
            .iter()
            .map(|e| {
                let t = e.ticket;
                let on = selected.as_deref() == Some(t.item.id.as_str());
                let (start, finish) = match (e.start, e.finish) {
                    (Some(s), Some(f)) => (s, f),
                    (Some(s), None) => (s, s.plus(1)),
                    (None, Some(f)) => (f.plus(-1), f),
                    (None, None) => (today, today),
                };
                let left = x(start);
                let w_bar = (x(finish) - left).max(4.);
                let mut words = if e.children > 0 {
                    t!("tickets-done-of", done = e.done, all = e.children)
                } else {
                    t!(
                        "tickets-done-share",
                        share = format!("{:.0}", e.progress * 100.)
                    )
                };
                if let Some((d, all)) = e.points {
                    words.push_str(&format!(
                        ", {}",
                        t!("tickets-points-of", done = d, all = all)
                    ));
                }
                if let Some(n) = e.late_by {
                    words.push_str(&format!(", {}", t!("tickets-late", n = n)));
                }
                let name = t!(
                    "tickets-bar",
                    key = &e.key,
                    title = &t.item.title,
                    start = start.to_string(),
                    end = finish.plus(-1).to_string(),
                    words = &words
                );
                let id = t.item.id.clone();
                let late = e.late_by.is_some();
                div()
                    .flex()
                    .items_center()
                    .h(px(ROW))
                    .child(
                        div()
                            .w(px(NAMES))
                            .flex_none()
                            .px_1()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(format!("{} {}", e.key, t.item.title)),
                    )
                    .child(
                        div()
                            .relative()
                            .h(px(ROW))
                            .w(px(width))
                            .child(today_line(ROW))
                            .child(
                                div()
                                    .id(SharedString::from(format!("tickets-epic-{}", e.key)))
                                    .absolute()
                                    .left(px(left))
                                    .top(px(4.))
                                    .w(px(w_bar))
                                    .h(px(ROW - 8.))
                                    .rounded(px(3.))
                                    .border_1()
                                    .border_color(c(if late {
                                        p.error_text
                                    } else if on {
                                        p.ui_muted
                                    } else {
                                        p.separator
                                    }))
                                    .bg(c(p.tree_hover))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(px(w_bar * e.progress.clamp(0., 1.) as f32))
                                            .bg(c(p.status_text(Status::Success))),
                                    )
                                    .semantics(
                                        Semantics::new(Role::Button)
                                            .name(name)
                                            .test_id(format!("tickets-epic-{}", e.key))
                                            .selected(on)
                                            .action(AxAction::Click)
                                            .effects(&[Effect::None]),
                                    )
                                    .on_click(cx.listener(
                                        move |this, _: &gpui::ClickEvent, window, cx| {
                                            window.focus(&this.focus, cx);
                                            this.select_item(&id, cx);
                                        },
                                    )),
                            ),
                    )
                    .child(div().pl_2().text_color(c(p.ui_dim)).child(words))
                    .into_any_element()
            })
            .collect();
        let none = r.epics.is_empty() && r.unscheduled.is_empty();
        let unscheduled = (!r.unscheduled.is_empty()).then(|| {
            let keys: Vec<String> = r
                .unscheduled
                .iter()
                .map(|t| format!("{} {}", t.key, t.item.title))
                .collect();
            panel(t!("tickets-unscheduled"))
                .id("tickets-roadmap-unscheduled")
                .children(keys.iter().map(|k| div().px_1().child(k.clone())))
                .semantics(
                    Semantics::new(Role::Group)
                        .name(t!("tickets-unscheduled-list", list = keys.join(", ")))
                        .test_id("tickets-roadmap-unscheduled"),
                )
        });
        div()
            .id("tickets-roadmap")
            .size_full()
            .overflow_scroll()
            .p_1()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().flex().gap_1().items_center().children(bar))
            .when(none, |d| d.child(warning(t!("tickets-roadmap-none"))))
            .child(
                div()
                    .flex()
                    .child(div().w(px(NAMES)).flex_none())
                    .child(scale_row),
            )
            .child(lane)
            .children(rows)
            .children(unscheduled)
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("tickets-roadmap"))
                    .test_id("tickets-roadmap"),
            )
            .into_any_element()
    }
}
