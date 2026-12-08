//! The Scrum, Gantt and Eisenhower boards over the work items (`SPEC-0352` v4 behaviours 61–71):
//! computed from the loaded store and a given day, without further file reads (behaviour 75). The
//! window's boards and the MCP tools `ticket_scrum`, `gantt_schedule` and `ticket_eisenhower` use
//! them.

use std::collections::BTreeMap;

use serde::Serialize;

use super::graph::Graph;
use super::planning::{Day, Iteration};
use super::{ItemChange, Kind, Loaded, Priority, State, Ticket};

/// The state `t` had at `secs` by its event log: the `created` line, then the `state` lines
/// before `secs`; `None` before it was created (behaviour 63).
pub fn state_at(t: &Ticket, secs: u64) -> Option<State> {
    let as_state = |v: &serde_json::Value| v.as_str().and_then(State::from_name);
    let mut state = None;
    for e in t.events.iter().filter(|e| e.time < secs) {
        match e.field.as_str() {
            "created" => state = e.new.get("state").and_then(as_state),
            "state" => state = as_state(&e.new).or(state),
            _ => {}
        }
    }
    state
}

/// The day `t` first entered `state` by its event log.
pub fn first_day_in(t: &Ticket, state: State) -> Option<Day> {
    t.events
        .iter()
        .find(|e| e.field == "state" && e.new.as_str() == Some(state.name()))
        .map(|e| Day::of_secs(e.time))
}

/// The day `t` last reached `state` by its event log.
pub fn last_day_in(t: &Ticket, state: State) -> Option<Day> {
    t.events
        .iter()
        .rev()
        .find(|e| e.field == "state" && e.new.as_str() == Some(state.name()))
        .map(|e| Day::of_secs(e.time))
}

/// Backlog order (behaviour 61, v7 behaviour 95): ranked items by rank, then priority (critical
/// first), then age (older first), then key.
pub fn backlog_order(a: &Ticket, b: &Ticket) -> std::cmp::Ordering {
    super::rank::order(a, b).then_with(|| {
        (std::cmp::Reverse(a.item.priority), a.item.created, &a.key).cmp(&(
            std::cmp::Reverse(b.item.priority),
            b.item.created,
            &b.key,
        ))
    })
}

fn plannable(t: &Ticket) -> bool {
    !matches!(t.item.kind, Kind::Epic | Kind::Milestone)
}

fn points(t: &Ticket) -> u32 {
    t.item.planning.estimate.unwrap_or(0)
}

// ---------------------------------------------------------------------------------------------
// Scrum
// ---------------------------------------------------------------------------------------------

/// A row of the backlog (behaviour 61).
#[derive(Debug, Clone)]
pub struct BacklogRow<'a> {
    /// The item.
    pub ticket: &'a Ticket,
    /// The ended iteration it is carried over from.
    pub carried_from: Option<String>,
}

/// One group of the iteration (behaviour 62).
#[derive(Debug, Clone)]
pub struct Group<'a> {
    /// `to do`, `in progress` or `done`.
    pub name: &'static str,
    /// Its items in backlog order.
    pub tickets: Vec<&'a Ticket>,
    /// The sum of their estimates.
    pub points: u32,
}

/// One day of burndown and burnup (behaviour 63).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DayPoint {
    /// The day.
    pub day: Day,
    /// Estimates not done at the end of the day.
    pub remaining: u32,
    /// Estimates done at the end of the day.
    pub done: u32,
    /// All estimates of items that existed by then.
    pub scope: u32,
    /// The ideal remaining line, from the first day's scope to 0 on the last day.
    pub ideal: f64,
}

/// The done estimates of one ended iteration (behaviour 64).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Velocity {
    /// The iteration.
    pub iteration: String,
    /// Its last day.
    pub end: Day,
    /// Estimates of its items done by the end of its last day.
    pub done: u32,
}

/// The Scrum board (behaviours 61–65).
#[derive(Debug, Clone)]
pub struct Scrum<'a> {
    /// The backlog in its order.
    pub backlog: Vec<BacklogRow<'a>>,
    /// The sum of the backlog's estimates.
    pub backlog_points: u32,
    /// Backlog items without an estimate.
    pub backlog_unestimated: usize,
    /// The chosen iteration.
    pub iteration: Option<&'a Iteration>,
    /// Days left in it, today counted, when it has not ended.
    pub days_left: Option<i64>,
    /// To do, in progress, done.
    pub groups: Vec<Group<'a>>,
    /// Burndown and burnup per day.
    pub days: Vec<DayPoint>,
    /// The last six ended iterations, oldest first.
    pub velocity: Vec<Velocity>,
    /// The mean of the last three ended iterations.
    pub velocity_mean: Option<f64>,
    /// Keys of the iteration's items without an estimate.
    pub unestimated: Vec<String>,
    /// Items of the iteration left out for an unverified state (behaviour 65).
    pub unverified: usize,
}

/// The iteration shown first: the current one, else the next to start, else the last
/// (behaviour 62).
pub fn chosen_iteration(iterations: &[Iteration], today: Day) -> Option<&Iteration> {
    iterations
        .iter()
        .find(|i| i.contains(today))
        .or_else(|| iterations.iter().find(|i| i.start > today))
        .or_else(|| iterations.last())
}

/// The Scrum board over `shown` (the filtered items) of `loaded` on `today`, for the iteration
/// named `iteration` or the one of [`chosen_iteration`] (behaviours 61–65).
pub fn scrum<'a>(
    loaded: &'a Loaded,
    shown: &[&'a Ticket],
    iteration: Option<&str>,
    today: Day,
    show_closed: bool,
) -> Result<Scrum<'a>, String> {
    let its = &loaded.iterations;
    let ended = |name: &str| loaded.iteration(name).is_some_and(|i| i.end < today);
    let mut backlog: Vec<BacklogRow> = shown
        .iter()
        .filter(|t| t.item.state.is_open() && plannable(t))
        .filter_map(|t| match &t.item.planning.iteration {
            None => Some(BacklogRow {
                ticket: t,
                carried_from: None,
            }),
            Some(n) if ended(n) => Some(BacklogRow {
                ticket: t,
                carried_from: Some(n.clone()),
            }),
            Some(_) => None,
        })
        .collect();
    backlog.sort_by(|a, b| backlog_order(a.ticket, b.ticket));
    let chosen = match iteration {
        Some(n) => Some(
            loaded
                .iteration(n)
                .ok_or_else(|| format!("no iteration `{n}` in the store"))?,
        ),
        None => chosen_iteration(its, today),
    };
    let mut out = Scrum {
        backlog_points: backlog.iter().map(|r| points(r.ticket)).sum(),
        backlog_unestimated: backlog
            .iter()
            .filter(|r| r.ticket.item.planning.estimate.is_none())
            .count(),
        backlog,
        iteration: chosen,
        days_left: None,
        groups: Vec::new(),
        days: Vec::new(),
        velocity: Vec::new(),
        velocity_mean: None,
        unestimated: Vec::new(),
        unverified: 0,
    };
    for it in its.iter().filter(|i| i.end < today) {
        let done = members(loaded, &it.name)
            .filter(|t| t.state_verified && state_at(t, it.end.end_secs()) == Some(State::Done))
            .map(points)
            .sum();
        out.velocity.push(Velocity {
            iteration: it.name.clone(),
            end: it.end,
            done,
        });
    }
    let skip = out.velocity.len().saturating_sub(6);
    out.velocity.drain(..skip);
    let last3: Vec<u32> = out.velocity.iter().rev().take(3).map(|v| v.done).collect();
    if !last3.is_empty() {
        let mean = f64::from(last3.iter().sum::<u32>()) / last3.len() as f64;
        out.velocity_mean = Some((mean * 10.0).round() / 10.0);
    }
    let Some(it) = chosen else {
        return Ok(out);
    };
    if it.end >= today {
        out.days_left = Some(it.end.0 - today.0.max(it.start.0) + 1);
    }
    let mut groups = [
        Group {
            name: "to do",
            tickets: Vec::new(),
            points: 0,
        },
        Group {
            name: "in progress",
            tickets: Vec::new(),
            points: 0,
        },
        Group {
            name: "done",
            tickets: Vec::new(),
            points: 0,
        },
    ];
    let mut in_it: Vec<&Ticket> = shown
        .iter()
        .copied()
        .filter(|t| t.item.planning.iteration.as_deref() == Some(&it.name))
        .collect();
    in_it.sort_by(|a, b| backlog_order(a, b));
    for t in in_it {
        let g = match t.item.state {
            State::Proposed | State::Ready | State::Assigned | State::Blocked => 0,
            State::InProgress | State::InReview => 1,
            State::Done => 2,
            State::Failed | State::Cancelled if show_closed => 2,
            State::Failed | State::Cancelled => continue,
        };
        groups[g].points += points(t);
        groups[g].tickets.push(t);
    }
    out.groups = groups.into();
    let all: Vec<&Ticket> = members(loaded, &it.name).collect();
    out.unverified = all.iter().filter(|t| !t.state_verified).count();
    out.unestimated = all
        .iter()
        .filter(|t| t.state_verified && t.item.planning.estimate.is_none())
        .map(|t| t.key.clone())
        .collect();
    out.unestimated.sort();
    let last = it.end.min(today);
    let span = (it.end.0 - it.start.0).max(1) as f64;
    let mut first_scope = None;
    let mut d = it.start;
    while d <= last {
        let mut p = DayPoint {
            day: d,
            remaining: 0,
            done: 0,
            scope: 0,
            ideal: 0.0,
        };
        for t in all.iter().filter(|t| t.state_verified) {
            match state_at(t, d.end_secs()) {
                None => continue,
                Some(State::Done) => p.done += points(t),
                Some(State::Cancelled) => continue,
                Some(_) => p.remaining += points(t),
            }
            p.scope += points(t);
        }
        let first = *first_scope.get_or_insert(p.scope);
        p.ideal = f64::from(first) * (it.end.0 - d.0) as f64 / span;
        p.ideal = (p.ideal * 10.0).round() / 10.0;
        out.days.push(p);
        d = d.plus(1);
    }
    Ok(out)
}

fn members<'a>(loaded: &'a Loaded, name: &'a str) -> impl Iterator<Item = &'a Ticket> + 'a {
    loaded
        .tickets
        .iter()
        .filter(move |t| t.item.planning.iteration.as_deref() == Some(name))
}

// ---------------------------------------------------------------------------------------------
// Gantt
// ---------------------------------------------------------------------------------------------

/// One scheduled item (behaviours 66–68). Days are half-open: the bar covers `start` up to the
/// day before `finish`; a milestone has `start == finish`.
#[derive(Debug, Clone)]
pub struct Bar<'a> {
    /// The item.
    pub ticket: &'a Ticket,
    /// Days.
    pub duration: i64,
    /// Earliest start.
    pub start: Day,
    /// Earliest finish (exclusive).
    pub finish: Day,
    /// Latest start.
    pub latest_start: Day,
    /// Latest finish (exclusive).
    pub latest_finish: Day,
    /// Latest start minus earliest start.
    pub slack: i64,
    /// Unfinished with slack 0.
    pub critical: bool,
    /// Days its last day lies after its due date.
    pub late_by: Option<i64>,
    /// Done: fixed from the event log.
    pub done: bool,
    /// Indices of the scheduled items it depends on.
    pub depends_on: Vec<usize>,
}

impl Bar<'_> {
    /// Whether it is a milestone (0 days).
    pub fn milestone(&self) -> bool {
        self.ticket.item.kind == Kind::Milestone
    }
}

/// The schedule (behaviours 66–68).
#[derive(Debug, Clone)]
pub struct Schedule<'a> {
    /// Scheduled items by earliest start, then key.
    pub bars: Vec<Bar<'a>>,
    /// The critical path, indices into `bars`, from the item to do first.
    pub critical_path: Vec<usize>,
    /// The latest earliest finish.
    pub finish: Option<Day>,
    /// Cycles left out, as keys.
    pub cycles: Vec<Vec<String>>,
}

/// An item's duration in days (behaviour 66).
pub fn duration_of(t: &Ticket) -> i64 {
    let p = &t.item.planning;
    if t.item.kind == Kind::Milestone {
        return 0;
    }
    match (p.start, p.due, p.duration) {
        (Some(s), Some(d), _) => d.0 - s.0 + 1,
        (_, _, Some(n)) => i64::from(n),
        _ => 1,
    }
}

/// Schedules every item of `loaded` that is neither cancelled, an epic nor in a cycle by the
/// critical path method on `today` (behaviours 66–68).
pub fn schedule(loaded: &Loaded, today: Day) -> Schedule<'_> {
    let g = Graph::build(loaded);
    let cycles: Vec<Vec<String>> = g
        .cycles
        .iter()
        .map(|c| c.iter().map(|&i| g.nodes[i].ticket.key.clone()).collect())
        .collect();
    let tickets: Vec<&Ticket> = g
        .nodes
        .iter()
        .filter(|n| n.cycle.is_none())
        .map(|n| n.ticket)
        .filter(|t| t.item.state != State::Cancelled && t.item.kind != Kind::Epic)
        .collect();
    let index: BTreeMap<&str, usize> = tickets
        .iter()
        .enumerate()
        .map(|(i, t)| (t.item.id.as_str(), i))
        .collect();
    let deps: Vec<Vec<usize>> = tickets
        .iter()
        .map(|t| {
            t.item
                .depends_on
                .iter()
                .filter_map(|d| index.get(d.as_str()).copied())
                .collect()
        })
        .collect();
    // Topological order by key among the ready ones (Kahn), so the result is deterministic.
    let n = tickets.len();
    let mut waiting: Vec<usize> = deps.iter().map(Vec::len).collect();
    let mut users: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, ds) in deps.iter().enumerate() {
        for &d in ds {
            users[d].push(i);
        }
    }
    let mut ready: std::collections::BTreeSet<(&str, usize)> = (0..n)
        .filter(|&i| waiting[i] == 0)
        .map(|i| (tickets[i].key.as_str(), i))
        .collect();
    let mut order = Vec::with_capacity(n);
    while let Some(first) = ready.pop_first() {
        let i = first.1;
        order.push(i);
        for &u in &users[i] {
            waiting[u] -= 1;
            if waiting[u] == 0 {
                ready.insert((tickets[u].key.as_str(), u));
            }
        }
    }
    let mut es = vec![today; n];
    let mut ef = vec![today; n];
    let mut dur = vec![0i64; n];
    let mut done = vec![false; n];
    for &i in &order {
        let t = tickets[i];
        dur[i] = duration_of(t);
        if t.item.state == State::Done {
            done[i] = true;
            let end = last_day_in(t, State::Done).unwrap_or(Day::of_secs(t.item.created));
            let begin = first_day_in(t, State::InProgress)
                .or(t.item.planning.start)
                .unwrap_or(Day::of_secs(t.item.created))
                .min(end);
            es[i] = begin;
            ef[i] = if dur[i] == 0 { end } else { end.plus(1) };
            dur[i] = ef[i].0 - es[i].0;
            continue;
        }
        let mut start = today;
        if let Some(s) = t.item.planning.start {
            start = start.max(s);
        }
        for &d in &deps[i] {
            start = start.max(ef[d]);
        }
        es[i] = start;
        ef[i] = start.plus(dur[i]);
    }
    let finish = order.iter().map(|&i| ef[i]).max();
    let project = finish.unwrap_or(today);
    let mut lf = vec![project; n];
    let mut ls = vec![project; n];
    for &i in order.iter().rev() {
        let mut latest = project;
        for &u in users[i].iter().filter(|&&u| !done[u]) {
            latest = latest.min(ls[u]);
        }
        lf[i] = latest;
        ls[i] = latest.plus(-dur[i]);
    }
    let mut bars: Vec<Bar> = (0..n)
        .map(|i| {
            let t = tickets[i];
            let slack = if done[i] { 0 } else { ls[i].0 - es[i].0 };
            let last_day = if dur[i] == 0 { ef[i] } else { ef[i].plus(-1) };
            let late_by = t
                .item
                .planning
                .due
                .filter(|_| !done[i])
                .map(|due| last_day.0 - due.0)
                .filter(|&l| l > 0);
            Bar {
                ticket: t,
                duration: dur[i],
                start: es[i],
                finish: ef[i],
                latest_start: ls[i],
                latest_finish: lf[i],
                slack,
                critical: !done[i] && slack == 0,
                late_by,
                done: done[i],
                depends_on: deps[i].clone(),
            }
        })
        .collect();
    // Bars by earliest start, then key; dependencies renumbered.
    let mut by: Vec<usize> = (0..n).collect();
    by.sort_by(|&a, &b| (es[a], &tickets[a].key).cmp(&(es[b], &tickets[b].key)));
    let mut new_of = vec![0; n];
    for (new, &old) in by.iter().enumerate() {
        new_of[old] = new;
    }
    let mut sorted: Vec<Bar> = by.iter().map(|&i| bars[i].clone()).collect();
    for b in &mut sorted {
        for d in &mut b.depends_on {
            *d = new_of[*d];
        }
        b.depends_on.sort_unstable();
    }
    bars = sorted;
    // The critical path: back from the critical item finishing last that starts last, through
    // tight critical dependencies, ties by key.
    let mut path = Vec::new();
    let end = bars
        .iter()
        .enumerate()
        .filter(|(_, b)| b.critical && Some(b.finish) == finish)
        .max_by(|a, b| (a.1.start, &b.1.ticket.key).cmp(&(b.1.start, &a.1.ticket.key)))
        .map(|(i, _)| i);
    let mut at = end;
    while let Some(i) = at {
        path.push(i);
        at = bars[i]
            .depends_on
            .iter()
            .copied()
            .filter(|&d| bars[d].critical && bars[d].finish == bars[i].start)
            .min_by(|&a, &b| bars[a].ticket.key.cmp(&bars[b].ticket.key));
    }
    path.reverse();
    Schedule {
        bars,
        critical_path: path,
        finish,
        cycles,
    }
}

// ---------------------------------------------------------------------------------------------
// Eisenhower
// ---------------------------------------------------------------------------------------------

/// A quadrant of the matrix (behaviour 70).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Quadrant {
    /// Important and urgent.
    DoNow,
    /// Important, not urgent.
    Plan,
    /// Urgent, not important.
    HandOff,
    /// Neither.
    Later,
}

impl Quadrant {
    /// The quadrants in reading order.
    pub const ALL: [Quadrant; 4] = [
        Quadrant::DoNow,
        Quadrant::Plan,
        Quadrant::HandOff,
        Quadrant::Later,
    ];

    /// The name people read.
    pub fn label(self) -> &'static str {
        match self {
            Quadrant::DoNow => "Do now",
            Quadrant::Plan => "Plan",
            Quadrant::HandOff => "Hand off",
            Quadrant::Later => "Later",
        }
    }

    /// The name in tools.
    pub fn name(self) -> &'static str {
        match self {
            Quadrant::DoNow => "do_now",
            Quadrant::Plan => "plan",
            Quadrant::HandOff => "hand_off",
            Quadrant::Later => "later",
        }
    }

    /// Whether its items are important.
    pub fn important(self) -> bool {
        matches!(self, Quadrant::DoNow | Quadrant::Plan)
    }

    /// Whether its items are urgent.
    pub fn urgent(self) -> bool {
        matches!(self, Quadrant::DoNow | Quadrant::HandOff)
    }

    /// The quadrant of importance and urgency.
    pub fn of(important: bool, urgent: bool) -> Self {
        match (important, urgent) {
            (true, true) => Quadrant::DoNow,
            (true, false) => Quadrant::Plan,
            (false, true) => Quadrant::HandOff,
            (false, false) => Quadrant::Later,
        }
    }
}

/// Urgent by its due date: due within `days` days from `today`, or past (behaviour 70).
pub fn urgent_by_date(t: &Ticket, today: Day, days: u32) -> bool {
    t.item
        .planning
        .due
        .is_some_and(|d| d.0 <= today.0 + i64::from(days))
}

/// The quadrant of `t` (behaviour 70).
pub fn quadrant(t: &Ticket, today: Day, days: u32) -> Quadrant {
    Quadrant::of(
        t.item.priority >= Priority::High,
        t.item.planning.urgent || urgent_by_date(t, today, days),
    )
}

/// The matrix over the open plannable items of `shown`, each quadrant in backlog order
/// (behaviour 70).
pub fn matrix<'a>(shown: &[&'a Ticket], today: Day, days: u32) -> Vec<(Quadrant, Vec<&'a Ticket>)> {
    let mut out: Vec<(Quadrant, Vec<&Ticket>)> =
        Quadrant::ALL.iter().map(|&q| (q, Vec::new())).collect();
    for t in shown
        .iter()
        .copied()
        .filter(|t| t.item.state.is_open() && plannable(t))
    {
        let q = quadrant(t, today, days);
        if let Some((_, v)) = out.iter_mut().find(|(x, _)| *x == q) {
            v.push(t);
        }
    }
    for (_, v) in &mut out {
        v.sort_by(|a, b| backlog_order(a, b));
    }
    out
}

/// The change that moves `t` into `to` (behaviour 71); empty when it is there already.
pub fn move_to_quadrant(
    t: &Ticket,
    to: Quadrant,
    today: Day,
    days: u32,
) -> Result<ItemChange, String> {
    let mut change = ItemChange::default();
    let p = t.item.priority;
    if to.important() && p < Priority::High {
        change.priority = Some(Priority::High);
    } else if !to.important() && p >= Priority::High {
        change.priority = Some(Priority::Normal);
    }
    let by_date = urgent_by_date(t, today, days);
    if to.urgent() {
        if !t.item.planning.urgent && !by_date {
            change.planning.urgent = Some(true);
        }
    } else {
        if by_date {
            let due = t
                .item
                .planning
                .due
                .map(|d| d.to_string())
                .unwrap_or_default();
            return Err(format!(
                "urgent by its due date {due}; change the date in Edit"
            ));
        }
        if t.item.planning.urgent {
            change.planning.urgent = Some(false);
        }
    }
    Ok(change)
}
