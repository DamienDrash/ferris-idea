//! What ends a workspace by itself (SPEC-0386 behaviours 19–23, 28, 54, 69, 74): no real activity,
//! the longest runtime, a used-up budget, use that cannot be recorded, a start that takes too long.

use super::{Cause, Live, State, Workspaces, agents};
use crate::{
    activity::{Activity, SuspendReason},
    budget::{BudgetEvent, Meter, Resource, Scope},
    org::Role,
};

/// A start takes at most 30 minutes (behaviour 54).
const START_SECONDS: u64 = 30 * 60;
/// People are told this long before a stop (behaviour 69).
const NOTICE_SECONDS: u64 = 5 * 60;
/// The processor time in the last minute that makes a program count as work (behaviour 69).
const BUSY_MS: u64 = 1000;

/// A sign of life, judged from outside the container.
#[derive(Clone, Copy, Debug)]
pub enum Sign {
    /// A forwarded request that is a person's input, with their role; a viewer's never counts.
    Input(Role),
    /// What people's programs used in the last minute.
    Work {
        /// The server itself knows of a run, terminal, debug session or agent.
        known: bool,
        /// Processor time in milliseconds; `None` when nobody could say.
        cpu_ms: Option<u64>,
    },
    /// One of its AI agents works: a request of its credential, or processor time (behaviour 67j).
    Agent,
    /// Reading, a ping, presence, or anything the inner backend says about itself.
    Other,
}

/// What the caller has to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Tell the project's people with `run` that it stops at this time (Unix seconds).
    Notice(SuspendReason, u64),
    /// Tell them that this budget passed 80 %.
    Warning(Scope, Resource),
    /// End the programs, remove the container, then call [`Workspaces::gone`].
    Stop(Cause),
    /// End the AI agent with this id, then call [`Workspaces::agent_gone`] (behaviour 67i).
    EndAgent(String, Cause),
}

impl Workspaces {
    /// Notes a sign of life; only a person's input and real work delay the idle stop.
    pub fn observe(&mut self, project: &str, sign: Sign, now: u64) {
        let activity = match sign {
            Sign::Input(role) if role > Role::Viewer => Activity::Input,
            Sign::Work {
                known: true,
                cpu_ms: Some(BUSY_MS..),
            }
            | Sign::Agent => Activity::BusyProcess,
            _ => return,
        };
        if let Some((_, Some(live))) = self.projects.get_mut(project) {
            live.clock.observe(activity, now);
        }
    }

    /// Charges the time since the last call and says what is due, by project; called at least once a
    /// minute. `meter` is `None` when use cannot be recorded, which stops every workspace.
    pub fn tick(&mut self, mut meter: Option<&mut Meter>, now: u64) -> Vec<(String, Action)> {
        let budgets = self.limits.budgets;
        let mut out = Vec::new();
        for (project, (_, live)) in &mut self.projects {
            let (Some(live), Some(meter)) = (live, meter.as_deref_mut()) else {
                continue;
            };
            for event in live.charge(meter, &budgets, now) {
                // A used-up budget is asked for below, for every workspace and every time.
                if let BudgetEvent::Warning(scope, resource) = event {
                    out.push((project.clone(), Action::Warning(scope, resource)));
                }
            }
        }
        for a in &mut self.agents {
            let Some(meter) = meter.as_deref_mut() else {
                break;
            };
            for event in agents::charged(a, meter, &budgets, now) {
                if let BudgetEvent::Warning(scope, resource) = event {
                    out.push((a.project.clone(), Action::Warning(scope, resource)));
                }
            }
        }
        if self.listed().next().is_some() && self.save().is_err() {
            meter = None;
        }
        for (project, (state, live)) in &mut self.projects {
            let Some(live) = live else { continue };
            if matches!(state, State::Stopping(_)) {
                continue;
            }
            let recorded = match meter.as_deref_mut() {
                None => Err(Cause::Meter),
                Some(m) => m
                    .check_start(&budgets, &live.entry.starter, now)
                    .map_err(Cause::Budget),
            };
            let started = live.entry.started;
            let due = match state {
                State::Starting if now.saturating_sub(started) >= START_SECONDS => {
                    Some(Cause::StartTooLong)
                }
                State::Starting => None,
                _ => live.clock.due(now).map(Cause::Suspend),
            };
            if let Some(cause) = recorded.err().or(due) {
                *state = State::Stopping(cause.clone());
                out.push((project.clone(), Action::Stop(cause)));
            } else if *state == State::Running {
                let notices = live.notices(self.limits.idle_minutes, now);
                out.extend(notices.into_iter().map(|n| (project.clone(), n)));
            }
        }
        let max = agents::seconds(self.limits.max_hours);
        for a in &self.agents {
            let recorded = match meter.as_deref_mut() {
                None => Err(Cause::Meter),
                Some(m) => m
                    .check_start(&budgets, &a.starter, now)
                    .map_err(Cause::Budget),
            };
            let long = now.saturating_sub(a.started) >= max;
            let due = long.then_some(Cause::Suspend(SuspendReason::MaxRuntime));
            if let Some(cause) = recorded.err().or(due) {
                out.push((a.project.clone(), Action::EndAgent(a.id.clone(), cause)));
            }
        }
        out
    }
}

impl Live {
    /// The stops that are near and were not told yet. With the shortest idle time the notice waits
    /// for a minute without activity; otherwise people at work would get it again and again.
    fn notices(&mut self, idle_minutes: u64, now: u64) -> Vec<Action> {
        let quiet = (idle_minutes * 60).saturating_sub(60);
        let [idle, max] = self.clock.ends();
        let near = [
            (SuspendReason::Idle, idle, NOTICE_SECONDS.min(quiet)),
            (SuspendReason::MaxRuntime, max, NOTICE_SECONDS),
        ];
        let mut out = Vec::new();
        for ((why, end, before), told) in near.into_iter().zip(&mut self.told) {
            if now.saturating_add(before) >= end && *told != end {
                *told = end;
                out.push(Action::Notice(why, end));
            }
        }
        out
    }
}
