//! The to-do list (`SPEC-0352` v7 behaviours 104–107): the open items as one checklist in rank,
//! due and backlog order, ticking along the shortest legal path to `done` with every step written
//! (deviation D12), and adding a task ranked first.

use std::collections::VecDeque;

use super::plan_boards::backlog_order;
use super::planning::Day;
use super::{Actor, ItemChange, Kind, Loaded, Plan, State, Store, Ticket, rank};

/// Done items stay in the list this many days, with Show Closed (behaviour 104).
pub const DONE_DAYS: i64 = 14;

/// One row of the list.
#[derive(Debug, Clone)]
pub struct Row<'a> {
    /// The item.
    pub ticket: &'a Ticket,
    /// Ticked: the item is `done`.
    pub done: bool,
    /// "due today", "late by n days" or "due YYYY-MM-DD".
    pub due: Option<String>,
}

/// How the due date of an open item reads on `today` (behaviour 104).
pub fn due_text(t: &Ticket, today: Day) -> Option<String> {
    let due = t.item.planning.due?;
    Some(match due.0 - today.0 {
        0 => "due today".into(),
        n if n < 0 => format!("late by {} day{}", -n, if n == -1 { "" } else { "s" }),
        _ => format!("due {due}"),
    })
}

/// The list of the `shown` items on `today` (behaviours 104, 105): open items other than epics
/// by rank, due date and backlog order, then with `show_closed` the items done in the last
/// [`DONE_DAYS`] days, latest first.
pub fn todo<'a>(shown: &[&'a Ticket], today: Day, show_closed: bool) -> Vec<Row<'a>> {
    let mut open: Vec<&Ticket> = shown
        .iter()
        .copied()
        .filter(|t| t.item.kind != Kind::Epic && t.item.state.is_open())
        .collect();
    open.sort_by(|a, b| {
        rank::order(a, b)
            .then_with(|| {
                let due = |t: &Ticket| t.item.planning.due.map_or((1, 0), |d| (0, d.0));
                due(a).cmp(&due(b))
            })
            .then_with(|| backlog_order(a, b))
    });
    let mut rows: Vec<Row> = open
        .into_iter()
        .map(|t| Row {
            ticket: t,
            done: false,
            due: due_text(t, today),
        })
        .collect();
    if show_closed {
        let since = today.plus(-(DONE_DAYS - 1));
        let mut done: Vec<(Day, &Ticket)> = shown
            .iter()
            .copied()
            .filter(|t| t.item.kind != Kind::Epic && t.item.state == State::Done)
            .filter_map(|t| Some((super::plan_boards::last_day_in(t, State::Done)?, t)))
            .filter(|(d, _)| *d >= since)
            .collect();
        done.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.key.cmp(&b.1.key)));
        rows.extend(done.into_iter().map(|(_, t)| Row {
            ticket: t,
            done: true,
            due: None,
        }));
    }
    rows
}

/// The shortest path of the transition table from `from` to `done`, never through `assigned`
/// (it needs an assignee), without `from` (behaviour 106).
pub fn path_to_done(from: State) -> Vec<State> {
    let mut back: Vec<(State, State)> = Vec::new();
    let mut queue = VecDeque::from([from]);
    let mut seen = vec![from];
    while let Some(s) = queue.pop_front() {
        if s == State::Done {
            let mut path = vec![s];
            let mut at = s;
            while let Some(&(_, prev)) = back.iter().find(|(to, _)| *to == at) {
                if prev == from {
                    break;
                }
                path.push(prev);
                at = prev;
            }
            path.reverse();
            return path;
        }
        for &n in s.next() {
            if n != State::Assigned && !seen.contains(&n) {
                seen.push(n);
                back.push((n, s));
                queue.push_back(n);
            }
        }
    }
    Vec::new()
}

/// The plans that tick item `id` as `actor`: one change of state per step of
/// [`path_to_done`], each planned on the item as the step before left it. Nothing is planned when
/// a step is refused, so nothing is written (behaviour 106).
pub fn tick(
    store: &Store,
    loaded: &Loaded,
    id: &str,
    actor: &Actor,
    now: u64,
) -> Result<Vec<Plan>, String> {
    let t = loaded.resolve(id)?;
    if t.item.state == State::Done {
        return Err(format!("{} is done already", t.key));
    }
    let path = path_to_done(t.item.state);
    if path.is_empty() {
        return Err(format!("`{}` has no way to `done`", t.item.state));
    }
    let id = t.item.id.clone();
    let mut sim = loaded.clone();
    let mut plans = Vec::new();
    for to in path {
        let change = ItemChange {
            state: Some(to),
            ..ItemChange::default()
        };
        let plan = store.plan_update(&sim, &id, change, actor, now)?;
        if let Some(s) = sim.tickets.iter_mut().find(|s| s.item.id == id) {
            s.item = plan.item.clone();
            s.events.extend(plan.events.iter().cloned());
        }
        plans.push(plan);
    }
    Ok(plans)
}

/// The rank that puts a new item first in `rows` (behaviour 107).
pub fn first_rank(rows: &[Row<'_>]) -> Option<String> {
    let lowest = rows
        .iter()
        .filter_map(|r| r.ticket.item.planning.rank.as_deref())
        .min();
    rank::between(None, lowest)
}
