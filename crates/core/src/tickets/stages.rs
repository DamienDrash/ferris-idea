//! Stages on the Kanban board (`SPEC-0352` v7 behaviours 91–93): adjacent columns from
//! `proposed` to `blocked` joined under a name with one WIP limit. The states stay the fixed
//! states of the transition table; a stage only shows several of them together (D11).

use serde::{Deserialize, Serialize};

use super::board::{WIP_MAX, refusal};
use super::{State, Ticket, check_label};

/// The most stages of a board (behaviour 91).
pub const STAGES_MAX: usize = 6;
/// The columns a stage may join, in their order: `proposed` to `blocked` (behaviour 91).
pub const STAGE_STATES: [State; 6] = [
    State::Proposed,
    State::Ready,
    State::Assigned,
    State::InProgress,
    State::InReview,
    State::Blocked,
];

/// A stage: a name, adjacent states in column order and an optional WIP limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    /// Its name, with the rules of a label.
    pub name: String,
    /// Its states, adjacent in column order.
    pub states: Vec<State>,
    /// Its WIP limit, 1 to [`WIP_MAX`], over all its states.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wip: Option<u32>,
}

/// Checks `stages` with the rules of behaviour 91; a refusal names the stage.
pub fn check(stages: &[Stage]) -> Result<(), String> {
    if stages.len() > STAGES_MAX {
        return Err(format!("at most {STAGES_MAX} stages"));
    }
    let mut used: Vec<State> = Vec::new();
    for (i, s) in stages.iter().enumerate() {
        let name = &s.name;
        check_label(name).map_err(|e| format!("stage {}: the name {e}", i + 1))?;
        if stages[..i].iter().any(|o| &o.name == name) {
            return Err(format!("stage `{name}`: the name is used twice"));
        }
        let at: Vec<usize> = s
            .states
            .iter()
            .map(|st| {
                STAGE_STATES.iter().position(|c| c == st).ok_or_else(|| {
                    format!("stage `{name}`: `{st}` cannot be in a stage; only proposed to blocked")
                })
            })
            .collect::<Result<_, _>>()?;
        if at.is_empty() {
            return Err(format!("stage `{name}` has no state"));
        }
        if at.windows(2).any(|w| w[1] != w[0] + 1) {
            return Err(format!(
                "stage `{name}`: its states must be adjacent columns in order"
            ));
        }
        if let Some(st) = s.states.iter().find(|st| used.contains(st)) {
            return Err(format!(
                "stage `{name}`: `{st}` is in another stage already"
            ));
        }
        used.extend(&s.states);
        if let Some(w) = s.wip
            && !(1..=WIP_MAX).contains(&w)
        {
            return Err(format!("stage `{name}`: a WIP limit is 1 to {WIP_MAX}"));
        }
    }
    Ok(())
}

/// The header of a stage's states: "assigned · in progress · in review" (behaviour 92).
pub fn states_line(states: &[State]) -> String {
    states
        .iter()
        .map(|s| s.name().replace('_', " "))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The state a drop of `t` on a stage of `states` moves it to: the first in column order that the
/// table and its guard allow (behaviour 92). `Err("")` for a drop on its own stage.
pub fn target(t: &Ticket, states: &[State]) -> Result<State, String> {
    if states.contains(&t.item.state) {
        return Err(String::new());
    }
    if let Some(s) = states.iter().copied().find(|&s| refusal(t, s).is_none()) {
        return Ok(s);
    }
    let next: Vec<&str> = t.item.state.next().iter().map(|s| s.name()).collect();
    Err(format!(
        "`{}` cannot go to {}; it can go to: {}",
        t.item.state,
        states
            .iter()
            .map(|s| format!("`{s}`"))
            .collect::<Vec<_>>()
            .join(" or "),
        next.join(", ")
    ))
}
