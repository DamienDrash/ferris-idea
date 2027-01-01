//! The Scrum, Gantt and Eisenhower boards of the Tickets tool window (`SPEC-0352` v4 behaviours
//! 59–73): computed by [`ferris_idea_core::tickets::plan_boards`] from the store as read and drawn
//! as the Kanban board is (ADR-0009). A drop carries only the item's id; every change is written
//! as the person through [`crate::tickets_edit`].

use ferris_idea_core::tickets::board::View;
use ferris_idea_core::tickets::plan_boards::Quadrant;
use ferris_idea_core::tickets::planning::{Day, Iteration, PlanningChange};
use ferris_idea_core::tickets::{ItemChange, Ticket};
use ferris_idea_i18n::t;
use ferris_idea_ui::tooltip::Tip;
use gpui::{AnyElement, Context, Div, Entity, SharedString, Window, div, prelude::*, px};

use super::{CardDrag, TicketsToolView};
use crate::editor_view::EditorView;
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::tickets_edit::Edit;
use crate::tickets_words as words;
use crate::tips::Tipped;
use crate::workbench_view::c;

/// New Iteration or Edit Iteration: name, start, end and goal (v4 behaviour 62).
pub(super) struct IterForm {
    /// The iteration edited; `None` for New.
    editing: Option<String>,
    fields: [Entity<EditorView>; 4],
}

// not-shown: the fields' names in the test ids; `iteration_field` words them
const ITER_FIELDS: [&str; 4] = ["Name", "Start", "End", "Goal"];

/// The label of a field of the iteration form.
fn iteration_field(name: &str) -> String {
    match name {
        // not-shown: the key of a field
        "Name" => t!("tickets-plan-name"),
        // not-shown: the key of a field
        "Start" => t!("tickets-plan-start"),
        // not-shown: the key of a field
        "End" => t!("tickets-plan-end"),
        _ => t!("tickets-plan-goal"),
    }
}

/// The name of a quadrant.
fn quadrant(q: Quadrant) -> String {
    match q {
        Quadrant::DoNow => t!("tickets-plan-do-now"),
        Quadrant::Plan => t!("tickets-plan-plan"),
        Quadrant::HandOff => t!("tickets-plan-hand-off"),
        Quadrant::Later => t!("tickets-plan-later"),
    }
}
/// The width of a day on the Gantt board.
const DAY: f32 = 18.;
/// The height of a chart.
const CHART: f32 = 72.;
/// The height of a Gantt row and the gap between rows.
const ROW: f32 = 22.;
const ROW_GAP: f32 = 2.;
/// The width of the Gantt rows' names, left of the day scale.
const NAMES: f32 = 220.;

/// A panel of a board: a frame on the window's background with a muted heading (behaviour 73).
pub(super) fn panel(title: String) -> Div {
    let p = Palette::current();
    div()
        .p_1()
        .flex()
        .flex_col()
        .gap_1()
        .rounded(px(6.))
        .border_1()
        .border_color(c(p.separator))
        .child(div().px_1().text_color(c(p.ui_muted)).child(title))
}

/// A text line in the warning colour.
pub(super) fn warning(text: String) -> Div {
    let p = Palette::current();
    div()
        .px_1()
        .text_color(c(p.status_text(Status::Warning)))
        .child(text)
}

/// A bar chart with its text alternative (behaviour 73): per value its label, height and an
/// optional ideal mark.
fn chart(id: &str, name: &str, description: String, values: &[(String, f64, Option<f64>)]) -> Div {
    let p = Palette::current();
    let max = values
        .iter()
        .map(|(_, v, i)| v.max(i.unwrap_or(0.)))
        .fold(1., f64::max);
    let h = |v: f64| px((v / max) as f32 * CHART);
    div()
        .px_1()
        .flex()
        .flex_col()
        .child(div().text_color(c(p.ui_muted)).child(name.to_owned()))
        .child(
            div()
                .h(px(CHART))
                .flex()
                .items_end()
                .gap_0p5()
                .children(values.iter().map(|(label, v, ideal)| {
                    div()
                        .id(SharedString::from(format!("{id}-{label}")))
                        .relative()
                        .w(px(12.))
                        .h_full()
                        .flex()
                        .flex_col()
                        .justify_end()
                        .child(div().w_full().h(h(*v)).bg(c(p.accent)))
                        .when_some(*ideal, |d, i| {
                            d.child(
                                div()
                                    .absolute()
                                    .bottom(h(i))
                                    .w_full()
                                    .h(px(2.))
                                    .bg(c(p.ui_text)),
                            )
                        })
                        .tip_text(
                            format!("{id}-{label}"),
                            Tip {
                                title: format!("{label}: {v}"),
                                shortcut: String::new(),
                                details: Vec::new(),
                            },
                        )
                })),
        )
        .semantics(
            Semantics::new(Role::Image)
                .name(name.to_owned())
                .description(description)
                .test_id(id.to_owned()),
        )
}

/// One line of an arrow, in the Gantt rows' coordinates: from `(x, y)` `len` long, across or down.
struct Segment {
    x: f32,
    y: f32,
    len: f32,
    across: bool,
}

/// The arrows of the dependencies between the Gantt board's rows (v6 behaviour 81): out of the
/// predecessor's end to the right, along the gap above the dependent's row when it starts earlier,
/// into the dependent's start with an arrowhead. Critical arrows in the error colour and named so.
fn arrows(
    sch: &ferris_idea_core::tickets::plan_boards::Schedule<'_>,
    x: impl Fn(Day) -> gpui::Pixels,
) -> Vec<AnyElement> {
    let p = Palette::current();
    let on_path = |i: usize| sch.critical_path.contains(&i);
    let mid = |row: usize| row as f32 * (ROW + ROW_GAP) + ROW / 2.;
    let mut out = Vec::new();
    for (to, b) in sch.bars.iter().enumerate() {
        for &from in &b.depends_on {
            let a = &sch.bars[from];
            let critical = on_path(from) && on_path(to) && a.critical && b.critical;
            let colour = if critical { p.error_text } else { p.ui_muted };
            let xf = NAMES + f32::from(x(a.finish));
            let xs = NAMES + f32::from(x(b.start)) - if b.milestone() { 6. } else { 0. };
            let (yf, ys) = (mid(from), mid(to));
            let out_x = xf + 4.;
            let mut lines = vec![Segment {
                x: xf,
                y: yf,
                len: 4.,
                across: true,
            }];
            if xs >= out_x + 6. {
                lines.push(Segment {
                    x: out_x,
                    y: yf.min(ys),
                    len: (ys - yf).abs(),
                    across: false,
                });
                lines.push(Segment {
                    x: out_x,
                    y: ys,
                    len: xs - out_x,
                    across: true,
                });
            } else {
                // The dependent starts before the predecessor's end: along the gap above its row.
                let gap = if ys > yf {
                    ys - ROW / 2. - ROW_GAP / 2.
                } else {
                    ys + ROW / 2. + ROW_GAP / 2.
                };
                let back = xs - 6.;
                lines.push(Segment {
                    x: out_x,
                    y: yf.min(gap),
                    len: (gap - yf).abs(),
                    across: false,
                });
                lines.push(Segment {
                    x: back,
                    y: gap,
                    len: out_x - back,
                    across: true,
                });
                lines.push(Segment {
                    x: back,
                    y: gap.min(ys),
                    len: (ys - gap).abs(),
                    across: false,
                });
                lines.push(Segment {
                    x: back,
                    y: ys,
                    len: 6.,
                    across: true,
                });
            }
            let (fk, tk) = (&a.ticket.key, &b.ticket.key);
            let mut name = format!("{fk} → {tk}");
            if critical {
                name.push_str(", critical");
            }
            let test_id = format!("tickets-arrow-{fk}-{tk}");
            out.push(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .children(lines.into_iter().map(|l| {
                        let d = div().absolute().left(px(l.x)).top(px(l.y)).bg(c(colour));
                        if l.across {
                            d.w(px(l.len.max(1.))).h(px(1.))
                        } else {
                            d.w(px(1.)).h(px(l.len.max(1.)))
                        }
                    }))
                    .child(
                        div()
                            .id(SharedString::from(test_id.clone()))
                            .absolute()
                            .left(px(xs - 7.))
                            .top(px(ys - 8.))
                            .text_xs()
                            .text_color(c(colour))
                            .child("▸")
                            .tip_text(
                                test_id.clone(),
                                Tip {
                                    title: name.clone(),
                                    shortcut: String::new(),
                                    details: Vec::new(),
                                },
                            )
                            .semantics(Semantics::new(Role::Image).name(name).test_id(test_id)),
                    )
                    .into_any_element(),
            );
        }
    }
    out
}

impl TicketsToolView {
    /// Computes the boards for `day` instead of today (checks, v4 behaviour 60).
    pub fn set_today(&mut self, day: Day, cx: &mut Context<Self>) {
        self.model.set_today(day);
        cx.notify();
    }

    /// Chooses the iteration of the Scrum board (v4 behaviour 62).
    pub fn choose_iteration(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        self.model.set_iteration(name);
        cx.notify();
    }

    /// The iteration the Scrum board shows.
    fn shown_iteration(&self) -> Option<String> {
        Some(self.model.scrum()?.ok()?.iteration?.name.clone())
    }

    /// A backlog row dropped on the iteration, "Plan into", or a card dropped back on the
    /// backlog: sets or clears `iteration` as the person (v4 behaviour 62).
    pub fn plan(&mut self, id: &str, into: Option<String>, cx: &mut Context<Self>) {
        let Some(t) = self.model.ticket(id) else {
            return;
        };
        if t.item.planning.iteration == into {
            return;
        }
        let change = ItemChange {
            planning: PlanningChange {
                iteration: Some(into),
                ..PlanningChange::default()
            },
            ..ItemChange::default()
        };
        self.model.select_id(id.to_owned());
        let id = id.to_owned();
        self.send(
            Edit::Change {
                id,
                change: Box::new(change),
            },
            cx,
        );
    }

    /// A card dropped on the quadrant `to`: priority and `urgent` change as the person, or the
    /// refusal is the note (v4 behaviour 71).
    pub fn drop_quadrant(&mut self, id: &str, to: Quadrant, cx: &mut Context<Self>) {
        match self.model.quadrant_change(id, to) {
            Some(Err(why)) => self.set_note(Some(why), cx),
            Some(Ok(change)) if change != ItemChange::default() => {
                self.model.select_id(id.to_owned());
                let id = id.to_owned();
                self.send(
                    Edit::Change {
                        id,
                        change: Box::new(change),
                    },
                    cx,
                );
            }
            _ => {}
        }
    }

    /// Selects the item `id`, as a click on a Gantt bar does (v4 behaviour 69).
    pub fn select_item(&mut self, id: &str, cx: &mut Context<Self>) {
        self.model.select_id(id.to_owned());
        cx.notify();
    }

    /// New Iteration (`None`) or Edit Iteration of `name` (v4 behaviour 62).
    pub fn open_iteration_form(
        &mut self,
        name: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let it = name
            .as_deref()
            .and_then(|n| self.model.iterations().iter().find(|i| i.name == n))
            .cloned();
        if self.model.remote || !self.model.read() || (name.is_some() && it.is_none()) {
            return;
        }
        let today = self.model.today();
        let texts = it.as_ref().map_or_else(
            || {
                [
                    String::new(),
                    today.to_string(),
                    today.plus(13).to_string(),
                    String::new(),
                ]
            },
            |i| {
                [
                    i.name.clone(),
                    i.start.to_string(),
                    i.end.to_string(),
                    i.goal.clone(),
                ]
            },
        );
        let fields = texts.map(|t| {
            let f = cx.new(EditorView::field);
            f.update(cx, |f, cx| f.set_text(&t, cx));
            f
        });
        window.focus(&fields[0].read(cx).focus(), cx);
        self.form = None;
        self.note = None;
        self.iter_form = Some(IterForm {
            editing: it.map(|i| i.name),
            fields,
        });
        cx.notify();
    }

    /// Puts `text` in the iteration form's field `index`: Name, Start, End, Goal.
    pub fn set_iteration_text(&mut self, index: usize, text: &str, cx: &mut Context<Self>) {
        if let Some(f) = self.iter_form.as_ref().and_then(|f| f.fields.get(index)) {
            f.update(cx, |f, cx| f.set_text(text, cx));
        }
    }

    /// Whether the iteration form is open.
    pub fn iteration_form_open(&self) -> bool {
        self.iter_form.is_some()
    }

    /// Save of the iteration form; a bad date or bound is the note (v4 behaviour 58).
    pub fn save_iteration_form(&mut self, cx: &mut Context<Self>) {
        let Some(f) = &self.iter_form else {
            return;
        };
        let [name, start, end, goal] = f
            .fields
            .clone()
            .map(|f| f.read(cx).state.buffer.text().trim().to_owned());
        // Edit keeps the name: another name would be another iteration.
        let name = f.editing.clone().unwrap_or(name);
        let day = |field: &str, s: &str| {
            Day::parse(s).ok_or_else(|| t!("tickets-plan-not-date", field = field, text = s))
        };
        let it = day("start", &start).and_then(|start| {
            let it = Iteration {
                name,
                start,
                end: day("end", &end)?,
                goal,
            };
            it.check().map(|()| it)
        });
        match it {
            Ok(it) => {
                self.model.set_iteration(Some(it.name.clone()));
                self.send(Edit::Iteration(it), cx);
            }
            Err(e) => self.set_note(Some(e), cx),
        }
    }

    /// Cancel of the iteration form.
    pub fn cancel_iteration_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.iter_form = None;
        self.note = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// "Plan into" in the detail on the Scrum board (v4 behaviour 62).
    pub(super) fn plan_into(&self, t: &Ticket, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.model.board_settings().view != View::Scrum || !t.item.state.is_open() {
            return None;
        }
        let name = self.shown_iteration()?;
        if t.item.planning.iteration.as_deref() == Some(name.as_str()) {
            return None;
        }
        let id = t.item.id.clone();
        let label = t!("tickets-plan-into", name = name.as_str());
        Some(
            div()
                .pt_2()
                .child(Self::button(
                    "tickets-plan-into".into(),
                    label,
                    false,
                    Effect::Write,
                    cx,
                    move |this, _, cx| this.plan(&id, Some(name.clone()), cx),
                ))
                .into_any_element(),
        )
    }

    /// A card of the Scrum and Eisenhower boards: key, kind and estimate, title, a note.
    pub(super) fn plan_card(
        &self,
        t: &Ticket,
        extra: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let on = self
            .model
            .selected()
            .is_some_and(|s| s.item.id == t.item.id);
        let est = t
            .item
            .planning
            .estimate
            .map_or_else(|| "–".to_owned(), |e| e.to_string());
        let mut name = format!(
            "{} {} [{}] estimate {est}",
            t.key, t.item.title, t.item.state
        );
        if let Some(e) = &extra {
            name.push_str(&format!(", {e}"));
        }
        let id = t.item.id.clone();
        let drag = CardDrag {
            id: id.clone(),
            title: format!("{} {}", t.key, t.item.title),
        };
        div()
            .id(SharedString::from(format!("tickets-card-{}", t.key)))
            .w_full()
            .p_2()
            .flex()
            .flex_col()
            .rounded(px(6.))
            .border_1()
            .border_color(c(p.separator))
            .bg(c(if on { p.tree_selection } else { p.island }))
            .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
            .child(
                div()
                    .text_color(c(p.ui_dim))
                    .child(format!("{} {} · {est}", t.key, t.item.kind)),
            )
            .child(div().whitespace_normal().child(t.item.title.clone()))
            .when_some(extra, |d, e| {
                d.child(div().text_color(c(p.ui_dim)).child(e))
            })
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(name)
                    .test_id(format!("tickets-card-{}", t.key))
                    .selected(on)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_drag(drag, |d, _, _, cx| {
                cx.new(|_| crate::remote_view::DragGhost(d.title.clone()))
            })
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.select_item(&id, cx);
            }))
            .into_any_element()
    }

    /// The Scrum board: the backlog beside the chosen iteration with its groups, burndown and
    /// velocity (v4 behaviours 61–65).
    pub(super) fn scrum_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let in_hours = self.model.board_settings().estimate_unit;
        let unit = in_hours.name();
        let s = match self.model.scrum() {
            Some(Ok(s)) => s,
            Some(Err(e)) => return warning(e).into_any_element(),
            None => return div().into_any_element(),
        };
        let rows: Vec<AnyElement> = s
            .backlog
            .iter()
            .map(|r| {
                let from = r
                    .carried_from
                    .as_ref()
                    .map(|n| t!("tickets-plan-from", name = n));
                let onto = r.ticket.item.id.clone();
                div()
                    .on_drop(cx.listener(move |this, d: &CardDrag, _, cx| {
                        cx.stop_propagation();
                        this.drop_on_backlog(&d.id, &onto, cx)
                    }))
                    .child(self.plan_card(r.ticket, from, cx))
                    .into_any_element()
            })
            .collect();
        let rest = t!(
            "tickets-plan-unestimated-count",
            points = words::estimate(s.backlog_points, in_hours),
            count = s.backlog_unestimated
        );
        let backlog = panel(t!("tickets-plan-backlog-head", rest = rest))
            .id("tickets-backlog")
            .w(px(260.))
            .flex_none()
            .drag_over::<CardDrag>(move |st, _, _, _| st.bg(c(p.tree_hover)))
            .on_drop(cx.listener(|this, d: &CardDrag, _, cx| this.plan(&d.id, None, cx)))
            .children(rows)
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("tickets-plan-backlog"))
                    .test_id("tickets-backlog"),
            );
        let mut choices: Vec<AnyElement> = self
            .model
            .iterations()
            .iter()
            .map(|i| {
                let name = i.name.clone();
                let on = s.iteration.is_some_and(|c| c.name == i.name);
                Self::button(
                    format!("tickets-iteration-{}", i.name),
                    i.name.clone(),
                    on,
                    Effect::None,
                    cx,
                    move |this, _, cx| this.choose_iteration(Some(name.clone()), cx),
                )
            })
            .collect();
        choices.push(Self::button(
            "tickets-iteration-new".into(),
            t!("tickets-plan-new"),
            false,
            Effect::Write,
            cx,
            |this, window, cx| this.open_iteration_form(None, window, cx),
        ));
        let mut body: Vec<AnyElement> = Vec::new();
        if let Some(it) = s.iteration {
            let name = it.name.clone();
            choices.push(Self::button(
                "tickets-iteration-edit".into(),
                t!("tickets-plan-edit"),
                false,
                Effect::Write,
                cx,
                move |this, window, cx| this.open_iteration_form(Some(name.clone()), window, cx),
            ));
            let left = s.days_left.map_or_else(
                || t!("tickets-plan-ended"),
                |n| t!("tickets-plan-days-left", count = n),
            );
            body.push(
                div()
                    .px_1()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(format!("{}  {} – {}  {left}", it.name, it.start, it.end))
                    .into_any_element(),
            );
            if !it.goal.is_empty() {
                body.push(div().px_1().child(it.goal.clone()).into_any_element());
            }
            let groups: Vec<AnyElement> = s
                .groups
                .iter()
                .map(|g| {
                    let cards: Vec<AnyElement> = g
                        .tickets
                        .iter()
                        .map(|t| self.plan_card(t, None, cx))
                        .collect();
                    let id = format!("tickets-group-{}", g.name.replace(' ', "-"));
                    let name = match g.name {
                        "to do" => t!("tickets-plan-group-todo"),
                        "in progress" => t!("tickets-plan-group-progress"),
                        _ => t!("tickets-plan-group-done"),
                    };
                    let title = format!("{name}  {}", words::estimate(g.points, in_hours));
                    panel(title.clone())
                        .flex_1()
                        .min_w_0()
                        .children(cards)
                        .semantics(Semantics::new(Role::Group).name(title).test_id(id))
                        .into_any_element()
                })
                .collect();
            body.push(div().flex().gap_1().children(groups).into_any_element());
            let days: Vec<(String, f64, Option<f64>)> = s
                .days
                .iter()
                .map(|d| (d.day.to_string(), f64::from(d.remaining), Some(d.ideal)))
                .collect();
            let text = s
                .days
                .iter()
                .map(|d| {
                    t!(
                        "tickets-plan-burndown-day",
                        day = d.day.to_string(),
                        remaining = d.remaining,
                        done = d.done,
                        scope = d.scope,
                        ideal = format!("{:.1}", d.ideal)
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            body.push(
                chart(
                    "tickets-burndown",
                    &t!("tickets-plan-burndown"),
                    text,
                    &days,
                )
                .into_any_element(),
            );
            // The burnup as its own chart: done as bars, the scope as a mark (v6 behaviour 80).
            let up: Vec<(String, f64, Option<f64>)> = s
                .days
                .iter()
                .map(|d| {
                    (
                        d.day.to_string(),
                        f64::from(d.done),
                        Some(f64::from(d.scope)),
                    )
                })
                .collect();
            let text = s
                .days
                .iter()
                .map(|d| {
                    t!(
                        "tickets-plan-burnup-day",
                        day = d.day.to_string(),
                        done = d.done,
                        scope = d.scope
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            body.push(
                chart("tickets-burnup", &t!("tickets-plan-burnup"), text, &up).into_any_element(),
            );
            if !s.unestimated.is_empty() {
                let keys = s.unestimated.join(", ");
                body.push(warning(t!("tickets-plan-unestimated", keys = keys)).into_any_element());
            }
            if s.unverified > 0 {
                let n = s.unverified;
                body.push(warning(t!("tickets-plan-unverified", count = n)).into_any_element());
            }
        } else {
            body.push(warning(t!("tickets-plan-no-iteration")).into_any_element());
        }
        let bars: Vec<(String, f64, Option<f64>)> = s
            .velocity
            .iter()
            .map(|v| (v.iteration.clone(), f64::from(v.done), None))
            .collect();
        let mean = s.velocity_mean.map_or_else(
            || t!("tickets-plan-no-data"),
            |m| t!("tickets-plan-mean", mean = format!("{m:.1}"), unit = unit),
        );
        let text = s
            .velocity
            .iter()
            .map(|v| {
                t!(
                    "tickets-plan-velocity-row",
                    iteration = v.iteration.as_str(),
                    end = v.end.to_string(),
                    done = v.done
                )
            })
            .chain(std::iter::once(t!(
                "tickets-plan-velocity-mean",
                mean = mean.as_str()
            )))
            .collect::<Vec<_>>()
            .join("; ");
        body.push(
            chart(
                "tickets-velocity",
                &t!("tickets-plan-velocity", mean = mean.as_str()),
                text,
                &bars,
            )
            .into_any_element(),
        );
        let iteration = panel(t!("tickets-plan-iteration"))
            .id("tickets-iteration")
            .flex_1()
            .min_w_0()
            .drag_over::<CardDrag>(move |st, _, _, _| st.bg(c(p.tree_hover)))
            .on_drop(cx.listener(|this, d: &CardDrag, _, cx| {
                if let Some(name) = this.shown_iteration() {
                    this.plan(&d.id, Some(name), cx);
                }
            }))
            .child(div().flex().flex_wrap().gap_1().children(choices))
            .children(body)
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("tickets-plan-iteration"))
                    .test_id("tickets-iteration"),
            );
        div()
            .id("tickets-scrum")
            .size_full()
            .overflow_y_scroll()
            .p_1()
            .flex()
            .gap_1()
            .items_start()
            .child(backlog)
            .child(iteration)
            .semantics(
                Semantics::new(Role::Group)
                    // not-shown: the name of a method, alike in every language
                    .name("Scrum")
                    .test_id("tickets-scrum"),
            )
            .into_any_element()
    }

    /// The Gantt board: a day scale, a line at today and a bar per item (v4 behaviour 69).
    pub(super) fn gantt_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let Some(sch) = self.model.schedule() else {
            return div().into_any_element();
        };
        let today = self.model.today();
        let first = sch
            .bars
            .iter()
            .map(|b| b.start)
            .min()
            .unwrap_or(today)
            .min(today);
        let last = sch
            .bars
            .iter()
            .map(|b| b.latest_finish.max(b.finish))
            .max()
            .unwrap_or(today)
            .max(today.plus(1));
        let days = (last.0 - first.0 + 1).clamp(1, 400);
        let x = move |d: Day| px((d.0 - first.0) as f32 * DAY);
        let width = px(days as f32 * DAY);
        let mut scale: Vec<AnyElement> = Vec::new();
        for i in 0..days {
            let d = first.plus(i);
            let text = d.to_string();
            if i == 0 || text.ends_with("-01") {
                scale.push(
                    div()
                        .absolute()
                        .left(x(d))
                        .top_0()
                        .child(text[..7].to_owned())
                        .into_any_element(),
                );
            }
            let n = text[8..].trim_start_matches('0').to_owned();
            scale.push(
                div()
                    .absolute()
                    .left(x(d))
                    .top(px(16.))
                    .w(px(DAY))
                    .text_xs()
                    .child(n)
                    .into_any_element(),
            );
        }
        let selected = self.model.selected().map(|t| t.item.id.clone());
        // The chosen baseline: a thin bar under each bar and its variance in words (v7
        // behaviour 114).
        let base = self.model.chosen_baseline();
        let variances = base.map(|b| ferris_idea_core::tickets::baseline::variances(b, &sch));
        let line = |d: Day| {
            div()
                .absolute()
                .left(x(d))
                .top_0()
                .bottom_0()
                .w(px(1.))
                .bg(c(p.ui_text))
        };
        let rows: Vec<AnyElement> = sch
            .bars
            .iter()
            .map(|b| {
                let t = b.ticket;
                let mut name = if b.milestone() {
                    t!(
                        "tickets-plan-milestone",
                        key = t.key.as_str(),
                        title = t.item.title.as_str(),
                        date = b.start.to_string()
                    )
                } else {
                    t!(
                        "tickets-plan-bar",
                        key = t.key.as_str(),
                        title = t.item.title.as_str(),
                        from = b.start.to_string(),
                        to = b.finish.to_string()
                    )
                };
                if b.critical {
                    name.push_str(", critical");
                }
                if let Some(n) = b.late_by {
                    name = format!("{name}, {}", t!("tickets-plan-late", count = n));
                }
                if b.slack > 0 {
                    name = format!("{name}, {}", t!("tickets-plan-slack", count = b.slack));
                }
                let after: Vec<&str> = b
                    .depends_on
                    .iter()
                    .map(|&i| sch.bars[i].ticket.key.as_str())
                    .collect();
                if !after.is_empty() {
                    name = format!(
                        "{name}, {}",
                        t!("tickets-plan-after", keys = after.join(", "))
                    );
                }
                let then = base.and_then(|b| b.entry(&t.item.id));
                if let Some(v) = &variances {
                    let text = ferris_idea_core::tickets::baseline::variance_text(
                        v.get(&t.item.id).copied(),
                    );
                    name.push_str(&format!(", {text}"));
                }
                let colour = if b.critical {
                    p.error_text
                } else if b.done {
                    p.ui_dim
                } else {
                    p.accent
                };
                let on = selected.as_deref() == Some(t.item.id.as_str());
                let mark = if b.milestone() {
                    div()
                        .absolute()
                        .left(x(b.start) - px(6.))
                        .text_color(c(colour))
                        .child("◆")
                } else {
                    let w = px((b.finish.0 - b.start.0).max(1) as f32 * DAY);
                    div()
                        .absolute()
                        .left(x(b.start))
                        .top(px(4.))
                        .h(px(14.))
                        .w(w)
                        .rounded(px(3.))
                        .bg(c(colour))
                };
                let id = t.item.id.clone();
                let test_id = format!("tickets-bar-{}", t.key);
                div()
                    .id(SharedString::from(test_id.clone()))
                    .flex()
                    .h(px(ROW))
                    .rounded(px(4.))
                    .when(on, |d| d.bg(c(p.tree_selection)))
                    .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .child(
                        div()
                            .w(px(NAMES))
                            .flex_none()
                            .px_1()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(format!("{} {}", t.key, t.item.title)),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .w(width)
                            .h_full()
                            .child(line(today))
                            .child(mark)
                            .when_some(then, |d, e| {
                                d.child(
                                    div()
                                        .absolute()
                                        .left(x(e.start))
                                        .top(px(19.))
                                        .h(px(3.))
                                        .w(px((e.finish.0 - e.start.0).max(1) as f32 * DAY))
                                        .bg(c(p.ui_muted)),
                                )
                            })
                            .when(b.slack > 0 && !b.done, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .left(x(b.finish))
                                        .top(px(10.))
                                        .h(px(1.))
                                        .w(px(b.slack as f32 * DAY))
                                        .bg(c(p.ui_muted)),
                                )
                            })
                            .when_some(b.late_by, |d, n| {
                                d.child(
                                    warning(t!("tickets-plan-late", count = n))
                                        .absolute()
                                        .left(x(b.finish) + px(4.))
                                        .whitespace_nowrap(),
                                )
                            }),
                    )
                    .tip_text(
                        test_id.clone(),
                        Tip {
                            title: name.clone(),
                            shortcut: String::new(),
                            details: Vec::new(),
                        },
                    )
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(name)
                            .test_id(test_id)
                            .selected(on)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        this.select_item(&id, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        let arrows = arrows(&sch, x);
        let path: Vec<&str> = sch
            .critical_path
            .iter()
            .map(|&i| sch.bars[i].ticket.key.as_str())
            .collect();
        let mut head = if path.is_empty() {
            t!("tickets-plan-no-path")
        } else {
            t!("tickets-plan-path", path = path.join(" → "))
        };
        if let Some(f) = sch.finish {
            head = format!(
                "{head}  ·  {}",
                t!("tickets-plan-finish", date = f.to_string())
            );
        }
        div()
            .id("tickets-gantt")
            .size_full()
            .overflow_scroll()
            .p_1()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(div().px_1().text_color(c(p.ui_muted)).child(head))
            .child(self.baseline_bar(sch.finish, cx))
            .children(
                sch.cycles
                    .iter()
                    .map(|cy| warning(t!("tickets-plan-cycle", path = cy.join(" → ")))),
            )
            .child(
                div()
                    .flex()
                    .h(px(34.))
                    .text_color(c(p.ui_muted))
                    .child(div().w(px(NAMES)).flex_none())
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .w(width)
                            .h_full()
                            .children(scale),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(ROW_GAP))
                    .children(rows)
                    .children(arrows),
            )
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("tickets-plan-gantt"))
                    .test_id("tickets-gantt"),
            )
            .into_any_element()
    }

    /// The Eisenhower matrix: four quadrants with their counts and cards (v4 behaviours 70, 71).
    pub(super) fn matrix_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let Some(m) = self.model.matrix() else {
            return div().into_any_element();
        };
        let days = self.model.board_settings().urgent_days;
        let mut cells: Vec<AnyElement> = m
            .iter()
            .map(|(q, cards)| {
                let q = *q;
                let cards: Vec<AnyElement> = cards
                    .iter()
                    .map(|t| {
                        let due = t
                            .item
                            .planning
                            .due
                            .map(|d| t!("tickets-plan-due", date = d.to_string()));
                        self.plan_card(t, due, cx)
                    })
                    .collect();
                let id = format!("tickets-quadrant-{}", q.name());
                panel(format!("{}  {}", quadrant(q), cards.len()))
                    .id(SharedString::from(id.clone()))
                    .flex_1()
                    .min_w_0()
                    .min_h(px(96.))
                    .drag_over::<CardDrag>(move |st, _, _, _| st.bg(c(p.tree_hover)))
                    .on_drop(cx.listener(move |this, d: &CardDrag, _, cx| {
                        this.drop_quadrant(&d.id, q, cx)
                    }))
                    .children(cards)
                    .semantics(Semantics::new(Role::Group).name(quadrant(q)).test_id(id))
                    .into_any_element()
            })
            .collect();
        let bottom = cells.split_off(2);
        div()
            .id("tickets-eisenhower")
            .size_full()
            .overflow_y_scroll()
            .p_1()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .px_1()
                    .text_color(c(p.ui_muted))
                    .child(t!("tickets-plan-matrix-rule", count = days)),
            )
            .child(div().flex().gap_1().children(cells))
            .child(div().flex().gap_1().children(bottom))
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("tickets-plan-eisenhower"))
                    .test_id("tickets-eisenhower"),
            )
            .into_any_element()
    }

    /// New Iteration or Edit Iteration in place of the detail (v4 behaviour 62).
    pub(super) fn iter_form_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let Some(f) = &self.iter_form else {
            return div().into_any_element();
        };
        let title = if f.editing.is_some() {
            t!("tickets-plan-edit-title")
        } else {
            t!("tickets-plan-new-title")
        };
        let rows = ITER_FIELDS.iter().zip(f.fields.iter()).map(|(label, e)| {
            div()
                .flex()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .w(px(90.))
                        .flex_none()
                        .text_color(c(p.ui_dim))
                        .child(iteration_field(label)),
                )
                .child(
                    crate::metrics::field_frame()
                        .flex_1()
                        .child(e.clone())
                        .semantics(
                            Semantics::new(Role::TextInput)
                                .name(iteration_field(label))
                                .test_id(format!(
                                    "tickets-iteration-form-{}",
                                    label.to_lowercase()
                                )),
                        ),
                )
        });
        div()
            .id("tickets-iteration-form")
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_2()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title.clone()),
            )
            .children(rows)
            .child(
                div()
                    .pt_2()
                    .flex()
                    .gap_1()
                    .child(Self::button(
                        "tickets-iteration-form-save".into(),
                        t!("tickets-plan-save"),
                        false,
                        Effect::Write,
                        cx,
                        |this, _, cx| this.save_iteration_form(cx),
                    ))
                    .child(Self::button(
                        "tickets-iteration-form-cancel".into(),
                        t!("tickets-plan-cancel"),
                        false,
                        Effect::None,
                        cx,
                        |this, window, cx| this.cancel_iteration_form(window, cx),
                    )),
            )
            .semantics(
                Semantics::new(Role::Group)
                    .name(title)
                    .test_id("tickets-iteration-form"),
            )
            .into_any_element()
    }
}
