//! Flow metrics of the work items for the project cockpit (`SPEC-0351` v2 behaviours 13 and 19):
//! throughput, lead and cycle time, WIP, blocked items and time, flow efficiency and incidents,
//! from each item's event log as it stood at a given time, and their weekly series. Items with an
//! unverified state are left out and counted (ADR-0034 decision 3).

use serde::Serialize;

use super::{Kind, State, Ticket};

/// Seconds of a week.
pub const WEEK: u64 = 7 * 86_400;
/// WIP and blocked items named at most (behaviour 13).
pub const NAMED_MAX: usize = 50;

/// The states that count as work in progress (behaviour 13).
pub const WIP_STATES: [State; 3] = [State::Assigned, State::InProgress, State::InReview];

/// The states of `t` up to `until` (inclusive): `(time, state)` from its `created` line and its
/// `state` lines, in time order.
pub fn timeline(t: &Ticket, until: u64) -> Vec<(u64, State)> {
    let as_state = |v: &serde_json::Value| v.as_str().and_then(State::from_name);
    let mut out = Vec::new();
    for e in t.events.iter().filter(|e| e.time <= until) {
        let s = match e.field.as_str() {
            "created" => e.new.get("state").and_then(as_state),
            "state" => as_state(&e.new),
            _ => None,
        };
        if let Some(s) = s {
            out.push((e.time, s));
        }
    }
    out
}

/// An item that stands in a state at the end, with how long it has stood there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Standing {
    /// Its key.
    pub key: String,
    /// The state.
    pub state: State,
    /// Seconds since it entered the state.
    pub age_seconds: u64,
}

/// One item that reached `done` in the period.
#[derive(Debug, Clone, Copy)]
struct Finished {
    lead: u64,
    cycle: Option<u64>,
    active: u64,
}

fn finished(line: &[(u64, State)], created: u64, start: u64, end: u64) -> Option<Finished> {
    let (done, _) = *line
        .iter()
        .rev()
        .find(|(t, s)| *s == State::Done && *t > start && *t <= end)?;
    let first_progress = line
        .iter()
        .find(|(t, s)| *s == State::InProgress && *t <= done)
        .map(|(t, _)| *t);
    let mut active = 0;
    for w in line.windows(2) {
        let ((from, s), (to, _)) = (w[0], w[1]);
        if s == State::InProgress && to <= done {
            active += to - from;
        }
    }
    Some(Finished {
        lead: done.saturating_sub(created),
        cycle: first_progress.map(|p| done - p),
        active,
    })
}

fn median(mut v: Vec<u64>) -> Option<u64> {
    if v.is_empty() {
        return None;
    }
    v.sort_unstable();
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2
    })
}

/// The state at the end of `line` and since when.
fn standing(line: &[(u64, State)]) -> Option<(State, u64)> {
    let (_, now) = *line.last()?;
    let since = line
        .iter()
        .rev()
        .take_while(|(_, s)| *s == now)
        .last()
        .map_or(0, |(t, _)| *t);
    Some((now, since))
}

/// The flow of the period `(start, end]` (behaviour 13).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Flow {
    /// Items read, unverified ones included.
    pub items: usize,
    /// Items that reached `done` in the period.
    pub throughput: usize,
    /// Per week, two decimals.
    pub throughput_per_week: f64,
    /// Median seconds from creation to `done`.
    pub lead_time_median: Option<u64>,
    /// Median seconds from the first `in_progress` to `done`.
    pub cycle_time_median: Option<u64>,
    /// Items in progress at the end, oldest first.
    pub wip: Vec<Standing>,
    /// Items blocked at the end, oldest first.
    pub blocked: Vec<Standing>,
    /// Seconds items spent in `blocked` inside the period.
    pub blocked_seconds: u64,
    /// Time in `in_progress` divided by cycle time, in per cent, two decimals.
    pub flow_efficiency: Option<f64>,
    /// Items of kind `incident` created in the period.
    pub incidents: usize,
    /// Items left out for an unverified state.
    pub unverified: usize,
}

/// The flow of `tickets` over `(start, end]` (behaviour 13).
pub fn flow(tickets: &[Ticket], start: u64, end: u64) -> Flow {
    let verified: Vec<&Ticket> = tickets.iter().filter(|t| t.state_verified).collect();
    let mut done = Vec::new();
    let mut wip = Vec::new();
    let mut blocked = Vec::new();
    let mut blocked_seconds = 0;
    let mut incidents = 0;
    for t in &verified {
        if t.item.created > end {
            continue;
        }
        if t.item.kind == Kind::Incident && t.item.created > start {
            incidents += 1;
        }
        let line = timeline(t, end);
        if let Some(f) = finished(&line, t.item.created, start, end) {
            done.push(f);
        }
        if let Some((state, since)) = standing(&line) {
            let s = Standing {
                key: t.key.clone(),
                state,
                age_seconds: end.saturating_sub(since),
            };
            if WIP_STATES.contains(&state) {
                wip.push(s);
            } else if state == State::Blocked {
                blocked.push(s);
            }
        }
        let mut points = line.clone();
        points.push((end, State::Proposed));
        for w in points.windows(2) {
            let ((from, s), (to, _)) = (w[0], w[1]);
            if s == State::Blocked {
                blocked_seconds += to.min(end).saturating_sub(from.max(start));
            }
        }
    }
    let order =
        |a: &Standing, b: &Standing| b.age_seconds.cmp(&a.age_seconds).then(a.key.cmp(&b.key));
    wip.sort_by(order);
    blocked.sort_by(order);
    let weeks = (end.saturating_sub(start)) as f64 / WEEK as f64;
    let cycle: Vec<u64> = done.iter().filter_map(|f| f.cycle).collect();
    let cycle_sum: u64 = cycle.iter().sum();
    let active: u64 = done
        .iter()
        .filter(|f| f.cycle.is_some())
        .map(|f| f.active)
        .sum();
    Flow {
        items: tickets.len(),
        throughput: done.len(),
        throughput_per_week: if weeks > 0.0 {
            (done.len() as f64 / weeks * 100.0).round() / 100.0
        } else {
            0.0
        },
        lead_time_median: median(done.iter().map(|f| f.lead).collect()),
        cycle_time_median: median(cycle),
        wip,
        blocked,
        blocked_seconds,
        flow_efficiency: (cycle_sum > 0)
            .then(|| (active as f64 / cycle_sum as f64 * 10_000.0).round() / 100.0),
        incidents,
        unverified: tickets.len() - verified.len(),
    }
}

/// One week of the flow series (behaviour 19).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FlowWeek {
    /// The week's start, seconds.
    pub week_start: u64,
    /// Items that reached `done` in the week.
    pub throughput: usize,
    /// Median cycle time of those items.
    pub cycle_time_median: Option<u64>,
    /// Items in progress at the week's end.
    pub wip: usize,
    /// Items blocked at the week's end.
    pub blocked: usize,
}

/// Weekly points over `(start, end]`, oldest first; the last week ends at `end` (behaviour 19).
pub fn weekly(tickets: &[Ticket], start: u64, end: u64) -> Vec<FlowWeek> {
    let mut out = Vec::new();
    let mut ws = start;
    while ws < end {
        let we = (ws + WEEK).min(end);
        let f = flow(tickets, ws, we);
        out.push(FlowWeek {
            week_start: ws,
            throughput: f.throughput,
            cycle_time_median: f.cycle_time_median,
            wip: f.wip.len(),
            blocked: f.blocked.len(),
        });
        ws = we;
    }
    out
}
