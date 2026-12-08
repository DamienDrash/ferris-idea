//! The roadmap timeline (`SPEC-0352` v7 behaviours 109–112): epics and milestones on a time
//! scale. An epic's span comes from its own dates, else from its children in the Gantt schedule;
//! its progress from its children's states and estimates. Days follow the schedule: `finish` is
//! exclusive.

use std::collections::BTreeMap;

use serde::Serialize;

use super::plan_boards::schedule;
use super::planning::Day;
use super::{Kind, Loaded, State, Ticket};

/// Where an end of an epic's span comes from (behaviour 109).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// The epic's own `start` or `due`.
    Own,
    /// Its children in the schedule.
    Children,
}

/// One epic of the roadmap (behaviours 109, 110).
#[derive(Debug, Clone, Serialize)]
pub struct Epic<'a> {
    /// The epic.
    #[serde(skip)]
    pub ticket: &'a Ticket,
    /// Its key.
    pub key: String,
    /// The first day.
    pub start: Option<Day>,
    /// Where it comes from.
    pub start_from: Option<Source>,
    /// The day after the last day.
    pub finish: Option<Day>,
    /// Where it comes from.
    pub finish_from: Option<Source>,
    /// Its children.
    pub children: usize,
    /// Its children that are `done`.
    pub done: usize,
    /// Done and all estimates of its children, when a child has one.
    pub points: Option<(u32, u32)>,
    /// Done share, 0 to 1; by its own state without children.
    pub progress: f64,
    /// Days its children finish after its `due`.
    pub late_by: Option<i64>,
}

/// A milestone of the roadmap (behaviour 110).
#[derive(Debug, Clone, Serialize)]
pub struct Milestone<'a> {
    /// The milestone.
    #[serde(skip)]
    pub ticket: &'a Ticket,
    /// Its key.
    pub key: String,
    /// Its `due`, else its earliest finish.
    pub day: Option<Day>,
    /// Days late, as on the Gantt board.
    pub late_by: Option<i64>,
}

/// The roadmap (behaviour 109).
#[derive(Debug, Clone)]
pub struct Roadmap<'a> {
    /// Scheduled epics by start, then key.
    pub epics: Vec<Epic<'a>>,
    /// Milestones by day, then key.
    pub milestones: Vec<Milestone<'a>>,
    /// Epics with neither a start nor a finish, by key.
    pub unscheduled: Vec<&'a Ticket>,
}

/// The roadmap of the `shown` epics and milestones over the whole store on `today`; done and
/// cancelled epics only with `show_closed` (behaviours 109, 110).
pub fn roadmap<'a>(
    loaded: &'a Loaded,
    shown: &[&'a Ticket],
    today: Day,
    show_closed: bool,
) -> Roadmap<'a> {
    let s = schedule(loaded, today);
    let bars: BTreeMap<&str, (Day, Day, Option<i64>)> = s
        .bars
        .iter()
        .map(|b| (b.ticket.item.id.as_str(), (b.start, b.finish, b.late_by)))
        .collect();
    let mut epics = Vec::new();
    let mut unscheduled = Vec::new();
    for &t in shown
        .iter()
        .filter(|t| t.item.kind == Kind::Epic && (show_closed || t.item.state.is_open()))
    {
        let kids: Vec<&Ticket> = loaded
            .tickets
            .iter()
            .filter(|c| c.item.parent.as_deref() == Some(t.item.id.as_str()))
            .collect();
        let spans: Vec<(Day, Day)> = kids
            .iter()
            .filter_map(|c| bars.get(c.item.id.as_str()).map(|b| (b.0, b.1)))
            .collect();
        let kid_start = spans.iter().map(|s| s.0).min();
        let kid_finish = spans.iter().map(|s| s.1).max();
        let p = &t.item.planning;
        let (start, start_from) = match (p.start, kid_start) {
            (Some(d), _) => (Some(d), Some(Source::Own)),
            (None, Some(d)) => (Some(d), Some(Source::Children)),
            _ => (None, None),
        };
        let own_finish = p.due.map(|d| d.plus(1));
        let (finish, finish_from) = match (own_finish, kid_finish) {
            (Some(d), _) => (Some(d), Some(Source::Own)),
            (None, Some(d)) => (Some(d), Some(Source::Children)),
            _ => (None, None),
        };
        if start.is_none() && finish.is_none() {
            unscheduled.push(t);
            continue;
        }
        let done = kids.iter().filter(|c| c.item.state == State::Done).count();
        let estimated = kids.iter().any(|c| c.item.planning.estimate.is_some());
        let points = estimated.then(|| {
            let e = |c: &&Ticket| c.item.planning.estimate.unwrap_or(0);
            (
                kids.iter()
                    .filter(|c| c.item.state == State::Done)
                    .map(e)
                    .sum(),
                kids.iter().map(e).sum(),
            )
        });
        let progress = match (points, kids.len()) {
            (Some((d, all)), _) if all > 0 => f64::from(d) / f64::from(all),
            (_, 0) => f64::from(u8::from(t.item.state == State::Done)),
            (_, n) => done as f64 / n as f64,
        };
        let late_by = match (own_finish, kid_finish) {
            (Some(due), Some(f)) if f > due => Some(f.0 - due.0),
            _ => None,
        };
        epics.push(Epic {
            ticket: t,
            key: t.key.clone(),
            start,
            start_from,
            finish,
            finish_from,
            children: kids.len(),
            done,
            points,
            progress: (progress * 100.0).round() / 100.0,
            late_by,
        });
    }
    epics.sort_by(|a, b| (a.start, &a.key).cmp(&(b.start, &b.key)));
    unscheduled.sort_by(|a, b| a.key.cmp(&b.key));
    let mut milestones: Vec<Milestone> = shown
        .iter()
        .filter(|t| t.item.kind == Kind::Milestone && (show_closed || t.item.state.is_open()))
        .map(|&t| {
            let bar = bars.get(t.item.id.as_str());
            Milestone {
                ticket: t,
                key: t.key.clone(),
                day: t.item.planning.due.or(bar.map(|b| b.1)),
                late_by: bar.and_then(|b| b.2),
            }
        })
        .collect();
    milestones.sort_by(|a, b| (a.day, &a.key).cmp(&(b.day, &b.key)));
    Roadmap {
        epics,
        milestones,
        unscheduled,
    }
}
