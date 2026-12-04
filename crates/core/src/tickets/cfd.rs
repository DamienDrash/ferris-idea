//! The cumulative flow diagram of the Flow board (`SPEC-0352` v6 behaviours 82–85): per day the
//! number of items in each state at the end of that day, by the event log as the burndown reads it,
//! computed from the loaded store without further file reads. The window's Flow board and the MCP
//! tool `ticket_flow` use it.

use serde::Serialize;

use super::plan_boards::state_at;
use super::planning::Day;
use super::{State, Ticket};

/// The shortest and longest period over MCP, in days (behaviour 82).
pub const DAYS_BOUNDS: (u32, u32) = (7, 365);

/// One day of the diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FlowDay {
    /// The day.
    pub day: Day,
    /// The count per state of [`Cfd::states`], in that order.
    pub counts: Vec<usize>,
}

/// The cumulative flow diagram (behaviour 82).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cfd {
    /// The states counted, in the table's order.
    pub states: Vec<State>,
    /// The days, oldest first, the last one today.
    pub days: Vec<FlowDay>,
    /// Items that reached `done` inside the period.
    pub done_in_period: usize,
    /// Items left out for an unverified state (behaviour 65).
    pub unverified: usize,
}

impl Cfd {
    /// The counts of the last day, per state.
    pub fn last(&self) -> Vec<(State, usize)> {
        self.days.last().map_or_else(Vec::new, |d| {
            self.states
                .iter()
                .copied()
                .zip(d.counts.iter().copied())
                .collect()
        })
    }
}

/// The states the diagram counts: every state in the table's order, `failed` and `cancelled`
/// only with `show_closed` (behaviour 82).
pub fn states(show_closed: bool) -> Vec<State> {
    super::board::COLUMNS
        .into_iter()
        .filter(|s| show_closed || !matches!(s, State::Failed | State::Cancelled))
        .collect()
}

/// The diagram over `shown` (the filtered items) for the `days` days up to `today`.
pub fn cfd(shown: &[&Ticket], today: Day, days: u32, show_closed: bool) -> Cfd {
    let states = states(show_closed);
    let first = today.plus(-(i64::from(days.max(1)) - 1));
    let verified: Vec<&Ticket> = shown.iter().copied().filter(|t| t.state_verified).collect();
    let mut out = Cfd {
        days: Vec::with_capacity(days as usize),
        done_in_period: 0,
        unverified: shown.len() - verified.len(),
        states,
    };
    // Each item's state at the end of every day, walked once along its event log.
    let mut counts = vec![vec![0usize; out.states.len()]; days.max(1) as usize];
    let start_secs = first.plus(-1).end_secs();
    for t in &verified {
        let mut d = first;
        let mut i = 0;
        while d <= today {
            if let Some(s) = state_at(t, d.end_secs())
                && let Some(col) = out.states.iter().position(|x| *x == s)
            {
                counts[i][col] += 1;
            }
            d = d.plus(1);
            i += 1;
        }
        let done = t.events.iter().any(|e| {
            e.field == "state"
                && e.new.as_str() == Some(State::Done.name())
                && e.time >= start_secs
                && e.time < today.end_secs()
        });
        if done {
            out.done_in_period += 1;
        }
    }
    let mut d = first;
    for c in counts {
        out.days.push(FlowDay { day: d, counts: c });
        d = d.plus(1);
    }
    out
}
