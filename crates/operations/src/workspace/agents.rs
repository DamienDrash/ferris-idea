//! The AI agents of the workspaces (SPEC-0386 behaviours 67c, 67i, 67j): how many a workspace has, that each is
//! in `running.json` before anything of it is made, and that its use is charged to who started it.

use std::fmt;

use super::{State, Workspaces, charge};
use crate::{
    budget::{BudgetEvent, BudgetRefusal, Meter},
    org::Budgets,
    running::AgentEntry,
};

/// The longest an agent runs (behaviour 67i); `workspaces.max_hours` when that is less.
const MAX_HOURS: u64 = 12;

/// The seconds an agent may run where a workspace may run `max_hours`.
pub(super) fn seconds(max_hours: u64) -> u64 {
    max_hours.min(MAX_HOURS) * 3600
}

/// Who asks for which agent.
#[derive(Clone, Copy, Debug)]
pub struct AgentAsk<'a> {
    /// The project of the workspace.
    pub project: &'a str,
    /// The person, charged for its use.
    pub person: &'a str,
    /// The new random id for its container, gateway, network and volume.
    pub id: &'a str,
    /// Its definition in the server's file.
    pub agent: &'a str,
    /// Its vCPUs.
    pub vcpus: u64,
    /// Its memory in MiB.
    pub memory_mib: u64,
}

/// Why an agent does not start (behaviour 67c), as far as the list and the meter know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentRefusal {
    /// Its workspace does not run.
    NoWorkspace,
    /// `workspaces.max_agents` is reached.
    MaxAgents(u64),
    /// The use cannot be recorded.
    Meter,
    /// A budget is used up.
    Budget(BudgetRefusal),
    /// `running.json` was not written.
    List(String),
}

impl fmt::Display for AgentRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoWorkspace => f.write_str("the workspace does not run"),
            Self::MaxAgents(n) => write!(
                f,
                "{n} AI agents run in this workspace already (workspaces.max_agents)"
            ),
            Self::Meter => f.write_str("its use cannot be recorded"),
            Self::Budget(why) => why.fmt(f),
            Self::List(why) => write!(f, "usage/running.json {why}"),
        }
    }
}

/// Charges the starter of `a` up to `now`.
pub(super) fn charged(
    a: &mut AgentEntry,
    meter: &mut Meter,
    budgets: &Budgets,
    now: u64,
) -> Vec<BudgetEvent> {
    let size = (a.vcpus, a.memory_mib);
    charge(
        &mut a.charged,
        (&a.starter, &a.project),
        size,
        (meter, budgets),
        now,
    )
}

impl Workspaces {
    /// Every agent whose container exists or may exist.
    pub fn agents(&self) -> &[AgentEntry] {
        &self.agents
    }

    /// Takes a place for an agent; after `Ok` it is in the list on the disk and the caller makes it.
    /// One that starts or ends counts like one that runs. `meter` is `None` when use cannot be
    /// recorded, which refuses.
    pub fn agent_start(
        &mut self,
        ask: AgentAsk<'_>,
        meter: Option<&mut Meter>,
        now: u64,
    ) -> Result<(), AgentRefusal> {
        if self.state(ask.project) != State::Running {
            return Err(AgentRefusal::NoWorkspace);
        }
        let max = self.limits.max_agents;
        let there = self.agents.iter().filter(|a| a.project == ask.project);
        if there.count() as u64 >= max {
            return Err(AgentRefusal::MaxAgents(max));
        }
        meter
            .ok_or(AgentRefusal::Meter)?
            .check_start(&self.limits.budgets, ask.person, now)
            .map_err(AgentRefusal::Budget)?;
        self.agents.push(AgentEntry {
            id: ask.id.into(),
            project: ask.project.into(),
            agent: ask.agent.into(),
            starter: ask.person.into(),
            vcpus: ask.vcpus,
            memory_mib: ask.memory_mib,
            started: now,
            charged: now,
        });
        self.save().map_err(|why| {
            self.agents.pop();
            AgentRefusal::List(why)
        })
    }

    /// The engine says that everything of agent `id` is gone since `at`: it is charged up to then; an error
    /// says what was not written.
    pub fn agent_gone(
        &mut self,
        id: &str,
        meter: Option<&mut Meter>,
        at: u64,
    ) -> Result<(), String> {
        let Some(place) = self.agents.iter().position(|a| a.id == id) else {
            return Ok(());
        };
        let mut gone = self.agents.remove(place);
        let metered = meter.map(|m| charged(&mut gone, m, &self.limits.budgets, at));
        self.save()?;
        metered
            .map(|_| ())
            .ok_or("its last use is not recorded".into())
    }
}
