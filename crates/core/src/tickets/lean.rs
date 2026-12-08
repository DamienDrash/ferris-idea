//! The Lean board (`SPEC-0352` v7 behaviours 101–103): the flow numbers of the cockpit's flow
//! tile for a period, the value stream per state, cycle times with nearest-rank percentiles and
//! the Kaizen board of the `improvement` items. Computed from the loaded store only.

use serde::Serialize;

use super::flow::{self, Flow, timeline};
use super::planning::Day;
use super::{Kind, State, Ticket};

/// The periods of the Lean board's toolbar in days; 30 is the default (behaviour 101).
pub const LEAN_DAYS: [u32; 3] = [14, 30, 90];
/// The bounds of `days` over MCP (behaviour 101).
pub const DAYS_BOUNDS: (u32, u32) = (7, 365);
/// Fewer finished items give "not enough data" for a percentile (behaviour 102).
pub const PERCENTILE_MIN: usize = 3;
/// The states that count as work in the value stream; the others before `done` are wait.
pub const WORK: [State; 2] = [State::InProgress, State::InReview];
/// The states of the value stream, in the table's order (everything before `done`).
pub const STREAM: [State; 6] = [
    State::Proposed,
    State::Ready,
    State::Assigned,
    State::InProgress,
    State::InReview,
    State::Blocked,
];

const DAY: f64 = 86_400.0;

fn days(secs: u64) -> f64 {
    (secs as f64 / DAY * 100.0).round() / 100.0
}

/// The `p`th percentile of `v` by nearest rank, or `None` below [`PERCENTILE_MIN`] values.
pub fn percentile(v: &[f64], p: u32) -> Option<f64> {
    if v.len() < PERCENTILE_MIN {
        return None;
    }
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let rank = (f64::from(p) / 100.0 * s.len() as f64).ceil() as usize;
    Some(s[rank.clamp(1, s.len()) - 1])
}

/// One state of the value stream (behaviour 101).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    /// The state.
    pub state: State,
    /// Mean days the finished items spent in it.
    pub mean_days: f64,
    /// `work` or `wait`.
    pub kind: &'static str,
}

/// An item finished in the period with its cycle time (behaviour 101).
#[derive(Debug, Clone, Serialize)]
pub struct CycleTime<'a> {
    /// The item.
    #[serde(skip)]
    pub ticket: &'a Ticket,
    /// Its key.
    pub key: String,
    /// The day it reached `done`.
    pub finished: Day,
    /// Days from its first `in_progress` to `done`.
    pub days: f64,
}

/// The Lean board (behaviour 101).
#[derive(Debug, Clone, Serialize)]
pub struct Lean<'a> {
    /// The cockpit's flow numbers for the period.
    pub flow: Flow,
    /// Lead time, 85th percentile in days.
    pub lead_p85: Option<f64>,
    /// Cycle time, median and 85th percentile in days.
    pub cycle_p50: Option<f64>,
    /// See `cycle_p50`.
    pub cycle_p85: Option<f64>,
    /// The value stream per state.
    pub value_stream: Vec<Step>,
    /// The share of work in the value stream in per cent, two decimals.
    pub efficiency: Option<f64>,
    /// The finished items with a cycle time, by day finished, then key.
    pub cycle_times: Vec<CycleTime<'a>>,
    /// Items left out because their state is not verified (behaviour 102).
    pub unverified: usize,
    /// Kaizen: To do, Doing and Done.
    #[serde(skip)]
    pub kaizen: [(&'static str, Vec<&'a Ticket>); 3],
}

/// When `t` last reached `done` inside `(start, end]`.
fn done_in(t: &Ticket, start: u64, end: u64) -> Option<(Vec<(u64, State)>, u64)> {
    let line = timeline(t, end);
    let done = line
        .iter()
        .rev()
        .find(|(at, s)| *s == State::Done && *at > start && *at <= end)?
        .0;
    Some((line, done))
}

/// The Lean board of the `shown` items for the `days` days up to `today` (behaviours 101, 102).
pub fn lean<'a>(shown: &[&'a Ticket], today: Day, days_back: u32) -> Lean<'a> {
    let end = today.end_secs() - 1;
    let start = end.saturating_sub(u64::from(days_back) * 86_400);
    let owned: Vec<Ticket> = shown.iter().map(|t| (*t).clone()).collect();
    let flow = flow::flow(&owned, start, end);
    let mut spent = [0u64; STREAM.len()];
    let mut finished = 0usize;
    let mut leads = Vec::new();
    let mut cycle_times = Vec::new();
    for &t in shown.iter().filter(|t| t.state_verified) {
        let Some((line, done)) = done_in(t, start, end) else {
            continue;
        };
        finished += 1;
        leads.push(days(done.saturating_sub(t.item.created)));
        for w in line.windows(2) {
            let ((from, s), (to, _)) = (w[0], w[1]);
            if to <= done
                && let Some(i) = STREAM.iter().position(|x| *x == s)
            {
                spent[i] += to - from;
            }
        }
        if let Some(&(p, _)) = line
            .iter()
            .find(|(at, s)| *s == State::InProgress && *at <= done)
        {
            cycle_times.push(CycleTime {
                ticket: t,
                key: t.key.clone(),
                finished: Day::of_secs(done),
                days: days(done - p),
            });
        }
    }
    cycle_times.sort_by(|a, b| (a.finished, &a.key).cmp(&(b.finished, &b.key)));
    let value_stream: Vec<Step> = STREAM
        .iter()
        .zip(spent)
        .map(|(&state, s)| Step {
            state,
            mean_days: if finished == 0 {
                0.0
            } else {
                days(s / finished as u64)
            },
            kind: if WORK.contains(&state) {
                "work"
            } else {
                "wait"
            },
        })
        .collect();
    let total: u64 = spent.iter().sum();
    let work: u64 = STREAM
        .iter()
        .zip(spent)
        .filter(|(s, _)| WORK.contains(s))
        .map(|(_, n)| n)
        .sum();
    let cycles: Vec<f64> = cycle_times.iter().map(|c| c.days).collect();
    let column = |states: &[State]| -> Vec<&'a Ticket> {
        shown
            .iter()
            .copied()
            .filter(|t| t.item.kind == Kind::Improvement && states.contains(&t.item.state))
            .collect()
    };
    let done: Vec<&'a Ticket> = shown
        .iter()
        .copied()
        .filter(|t| t.item.kind == Kind::Improvement && done_in(t, start, end).is_some())
        .collect();
    Lean {
        flow,
        lead_p85: percentile(&leads, 85),
        cycle_p50: percentile(&cycles, 50),
        cycle_p85: percentile(&cycles, 85),
        value_stream,
        efficiency: (total > 0).then(|| (work as f64 / total as f64 * 10_000.0).round() / 100.0),
        cycle_times,
        unverified: shown.iter().filter(|t| !t.state_verified).count(),
        kaizen: [
            (
                "To do",
                column(&[
                    State::Proposed,
                    State::Ready,
                    State::Assigned,
                    State::Blocked,
                ]),
            ),
            ("Doing", column(&WORK)),
            ("Done", done),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::percentile;

    #[test]
    fn percentiles_are_by_nearest_rank() {
        assert_eq!(percentile(&[1.0, 2.0], 50), None);
        let v = [5.0, 1.0, 4.0, 2.0, 3.0];
        assert_eq!(percentile(&v, 50), Some(3.0));
        assert_eq!(percentile(&v, 85), Some(5.0));
        assert_eq!(
            percentile(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0], 85),
            Some(9.0)
        );
    }
}
