//! The Scrumban board (`SPEC-0352` v7 behaviours 98–100): the Kanban board with its stages, WIP
//! limits, swimlanes and ranks over the items of one iteration (or all items), a Backlog column of
//! the open items outside it, pulling a backlog card into the iteration, and the planning trigger
//! that says when too few items stand ready.

use super::board::{self, Board, BoardSettings};
use super::plan_boards::{backlog_order, chosen_iteration};
use super::planning::{Day, Iteration, PlanningChange};
use super::{ItemChange, Kind, Loaded, State, Ticket, stages};

/// The planning trigger reached from below (behaviour 100).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trigger {
    /// Items of the shown iteration in `ready` or the stage that holds it.
    pub ready: usize,
    /// The trigger.
    pub trigger: u32,
}

impl Trigger {
    /// The column header's words (behaviour 100).
    pub fn line(&self) -> String {
        format!(
            "below the planning trigger: {} of {}",
            self.ready, self.trigger
        )
    }
}

/// The Scrumban board (behaviours 98–100).
#[derive(Debug, Clone)]
pub struct Scrumban<'a> {
    /// The iteration shown; `None` with "All items" or when the store has none.
    pub iteration: Option<&'a Iteration>,
    /// "All items": every item, no backlog column.
    pub all: bool,
    /// The Kanban columns over the iteration's items.
    pub board: Board<'a>,
    /// The Backlog column: open items of the filter outside the iteration, other than epics and
    /// milestones, in backlog order; empty with "All items".
    pub backlog: Vec<&'a Ticket>,
    /// Fewer items stand ready than the trigger.
    pub planning_due: Option<Trigger>,
    /// Days left of the iteration, today included; `None` past its end or without one.
    pub days_left: Option<i64>,
}

/// The Scrumban board of `loaded` over `shown` (the filtered items) on `today`: the iteration
/// named, the one of [`chosen_iteration`] for `None`, or every item with `all` (behaviours
/// 98–100). An unknown name is refused.
pub fn scrumban<'a>(
    loaded: &'a Loaded,
    shown: &[&'a Ticket],
    iteration: Option<&str>,
    all: bool,
    show_closed: bool,
    settings: &BoardSettings,
    today: Day,
) -> Result<Scrumban<'a>, String> {
    let iteration = match (all, iteration) {
        (true, _) => None,
        (false, Some(n)) => Some(
            loaded
                .iteration(n)
                .ok_or_else(|| format!("no iteration `{n}` in the store"))?,
        ),
        (false, None) => chosen_iteration(&loaded.iterations, today),
    };
    let member = |t: &Ticket| {
        all || iteration.is_some_and(|i| t.item.planning.iteration.as_deref() == Some(&i.name))
    };
    let members: Vec<&Ticket> = loaded.tickets.iter().filter(|t| member(t)).collect();
    let inside: Vec<&'a Ticket> = shown.iter().copied().filter(|t| member(t)).collect();
    let board = board::board_of(&members, &inside, show_closed, settings);
    let mut backlog: Vec<&'a Ticket> = if all {
        Vec::new()
    } else {
        shown
            .iter()
            .copied()
            .filter(|t| {
                t.item.state.is_open()
                    && !matches!(t.item.kind, Kind::Epic | Kind::Milestone)
                    && !member(t)
            })
            .collect()
    };
    backlog.sort_by(|a, b| backlog_order(a, b));
    let trigger = settings.ready_trigger;
    let planning_due = if trigger > 0 && iteration.is_some() {
        let states = settings
            .stage_of(State::Ready)
            .map_or_else(|| vec![State::Ready], |s| s.states.clone());
        let ready = members
            .iter()
            .filter(|t| states.contains(&t.item.state))
            .count();
        (ready < trigger as usize).then_some(Trigger { ready, trigger })
    } else {
        None
    };
    let days_left = iteration
        .filter(|i| i.end >= today)
        .map(|i| i.end.0 - today.max(i.start).0 + 1);
    Ok(Scrumban {
        iteration,
        all,
        board,
        backlog,
        planning_due,
        days_left,
    })
}

/// What pulling `t` onto the column of `to` writes (behaviour 99): its `iteration` set to
/// `iteration` and, when the table and its guard allow it (behaviours 49, 92), its state, as one
/// change; when the state is refused, the change sets only the iteration and the reason comes
/// with it.
pub fn pull(
    t: &Ticket,
    iteration: &str,
    to: State,
    settings: &BoardSettings,
) -> (ItemChange, Option<String>) {
    let mut change = ItemChange {
        planning: PlanningChange {
            iteration: Some(Some(iteration.to_owned())),
            ..PlanningChange::default()
        },
        ..ItemChange::default()
    };
    let states = settings
        .stage_of(to)
        .map_or_else(|| vec![to], |s| s.states.clone());
    let refused = match stages::target(t, &states) {
        Ok(s) => {
            change.state = Some(s);
            None
        }
        Err(e) => (!e.is_empty()).then_some(e),
    };
    (change, refused)
}

/// What dragging a card onto the Backlog writes: its iteration cleared, its state kept
/// (behaviour 99).
pub fn to_backlog() -> ItemChange {
    ItemChange {
        planning: PlanningChange {
            iteration: Some(None),
            ..PlanningChange::default()
        },
        ..ItemChange::default()
    }
}
