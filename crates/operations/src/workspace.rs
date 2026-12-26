//! The states of the workspaces of a self-hosted server (SPEC-0386 behaviours 51–54, 69–72, 74): one
//! per project, one start at a time, listed in `running.json` before anything is made. Every time is
//! passed in and nothing here talks to an engine: the caller makes and removes the containers and
//! reports back with [`Workspaces::running`] and [`Workspaces::gone`].

use std::{collections::BTreeMap, path::PathBuf};

use crate::{
    activity::{Activity, IdleClock, SuspendReason},
    budget::{BudgetEvent, BudgetRefusal, Meter, Sample},
    org::{Budgets, Role},
    running::{self, AgentEntry, Entry, Running},
    selfhost::SelfHostConfig,
    start_checks::{Checks, Refusal},
};

mod agents;
mod limits;

pub use agents::{AgentAsk, AgentRefusal};
pub use limits::{Action, Sign};

/// The longest gap charged at once: a workspace's first process ends it after at most 72 hours.
const MAX_GAP: u64 = 73 * 3600;

/// Crashes within this time count together; the third stops the workspace (behaviour 70).
const CRASH_SECONDS: u64 = 10 * 60;

/// What bounds every workspace, from the configuration.
#[derive(Clone, Debug)]
pub struct Limits {
    max_role: Role,
    vcpus: u64,
    memory_mib: u64,
    max_running: u64,
    max_agents: u64,
    idle_minutes: u64,
    max_hours: u64,
    budgets: Budgets,
    engine: String,
}

impl From<&SelfHostConfig> for Limits {
    fn from(c: &SelfHostConfig) -> Self {
        Self {
            max_role: c.max_role,
            vcpus: c.vcpus,
            memory_mib: c.memory_mib,
            max_running: c.max_running,
            max_agents: c.max_agents,
            idle_minutes: c.idle_minutes,
            max_hours: c.max_hours,
            budgets: c.organisation.budgets,
            engine: c.engine.display().to_string(),
        }
    }
}

/// Why a running workspace is stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Idle, or at its longest runtime (behaviour 28).
    Suspend(SuspendReason),
    /// This budget is used up (behaviour 23).
    Budget(BudgetRefusal),
    /// Its use cannot be recorded (behaviour 74).
    Meter,
    /// The start took 30 minutes (behaviour 54).
    StartTooLong,
    /// This person asked for it.
    Person(String),
    /// It runs another build than the server (behaviour 72).
    Upgrade,
    /// Its network, gateway or container is not as its start made it (behaviour 71, SPEC-0387
    /// behaviour 37).
    Unsound,
    /// Its backend crashed the third time within 10 minutes.
    Crashes,
    /// The server serves its project no longer.
    Unserved,
    /// Less than [`crate::start_checks::MIN_FREE_BYTES`] is known to be free (behaviour 74).
    Disk,
    /// The server shuts down.
    Shutdown,
}

/// The state of a project's workspace (behaviour 52).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// None exists.
    #[default]
    Stopped,
    /// It is being made.
    Starting,
    /// Its backend answers.
    Running,
    /// The server before this one listed it; the caller checks it (SPEC-0387 behaviour 37) and
    /// then calls [`Workspaces::running`], or stops it as [`Cause::Unsound`].
    Checking,
    /// The caller ends and removes it, then calls [`Workspaces::gone`].
    Stopping(Cause),
    /// It ended with this reason; only a person's start makes a new one.
    Failed(String),
}

/// A person's request that needs a workspace.
#[derive(Clone, Copy, Debug)]
pub struct Ask<'a> {
    /// The project.
    pub project: &'a str,
    /// The person.
    pub person: &'a str,
    /// Their role in the project; `viewer` without a room.
    pub role: Role,
    /// A new random id for the container, should one be made.
    pub id: &'a str,
}

/// The answer to an allowed start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// The caller makes the container now.
    Make,
    /// A start is under way; this one joined it.
    Joined,
    /// It runs.
    Runs,
}

/// A container that exists or may exist.
#[derive(Clone, Debug)]
struct Live {
    entry: Entry,
    /// When its backend crashed, within [`CRASH_SECONDS`].
    crashes: Vec<u64>,
    clock: IdleClock,
    /// The ends people were told of: idle, longest runtime.
    told: [u64; 2],
}

/// The workspaces of the server. While a container may exist, its project keeps its [`Live`].
#[derive(Debug)]
pub struct Workspaces {
    file: PathBuf,
    build: String,
    limits: Limits,
    cleared: bool,
    damaged: Option<String>,
    projects: BTreeMap<String, (State, Option<Live>)>,
    /// The agents whose container exists or may exist.
    agents: Vec<AgentEntry>,
}

impl Workspaces {
    /// Reads the list `usage/running.json` at the server's start (behaviour 71): a workspace of this
    /// `build` is to be checked, one of another to be stopped. None starts before [`Self::cleared`].
    pub fn open(file: PathBuf, limits: Limits, build: &str, now: u64) -> Self {
        let (listed, damaged) = match running::load(&file, now) {
            Ok(listed) => (listed, None),
            Err(why) => (Running::default(), Some(why)),
        };
        let project = |entry: Entry| {
            let state = if entry.build == build {
                State::Checking
            } else {
                State::Stopping(Cause::Upgrade)
            };
            (
                entry.project.clone(),
                (state, Some(limits.live(entry, now))),
            )
        };
        Self {
            projects: listed.workspaces.into_iter().map(project).collect(),
            agents: listed.agents,
            file,
            build: build.into(),
            limits,
            cleared: false,
            damaged,
        }
    }

    /// Why the list could not be read. What ran is then unknown, not nothing: the caller removes
    /// every container with the server's label and says that its last use was not charged.
    pub fn damaged(&self) -> Option<&str> {
        self.damaged.as_deref()
    }

    /// The engine has workspaces that the list does not name, so nobody knows what else it has: until
    /// [`Self::cleared`] any project may still run.
    pub fn unlisted(&mut self) {
        self.damaged
            .get_or_insert("does not name all of them".into());
    }

    /// Every container, gateway and network with the server's label that is not listed is removed.
    pub fn cleared(&mut self) -> Result<(), String> {
        self.save()?;
        (self.cleared, self.damaged) = (true, None);
        Ok(())
    }

    /// The state of a project's workspace.
    pub fn state(&self, project: &str) -> State {
        let found = self.projects.get(project);
        found.map_or(State::Stopped, |(state, _)| state.clone())
    }

    /// Whether the engine may have a container of `project`: one is listed, or what ran is not known. Then
    /// project code may run, whatever the state is called (behaviour 48).
    pub fn may_be_there(&self, project: &str) -> bool {
        self.damaged.is_some() || self.projects.get(project).is_some_and(|(_, l)| l.is_some())
    }

    /// When a running workspace ends if nothing more happens, and why (behaviour 28).
    pub fn ends(&self, project: &str) -> Option<(SuspendReason, u64)> {
        let (State::Running, Some(live)) = self.projects.get(project)? else {
            return None;
        };
        let [idle, max] = live.clock.ends();
        Some(if max <= idle {
            (SuspendReason::MaxRuntime, max)
        } else {
            (SuspendReason::Idle, idle)
        })
    }

    /// Every workspace whose container exists or may exist.
    pub fn listed(&self) -> impl Iterator<Item = (&Entry, &State)> {
        let all = self.projects.values();
        all.filter_map(|(state, live)| Some((&live.as_ref()?.entry, state)))
    }

    /// What [`Workspaces::start`] would answer, by the same checks; it changes nothing (behaviour 52a).
    pub fn would_start(
        &self,
        ask: &Ask<'_>,
        checks: &Checks,
        meter: Option<&mut Meter>,
        now: u64,
    ) -> Result<Start, Refusal> {
        self.may_run(ask.role)?;
        match self.projects.get(ask.project) {
            Some((State::Starting, _)) => return Ok(Start::Joined),
            Some((State::Running, _)) => return Ok(Start::Runs),
            _ if !self.cleared => return Err(Refusal::NotCleared(self.damaged.clone())),
            Some((_, Some(_))) => return Err(Refusal::NotGone),
            _ => {}
        }
        meter
            .ok_or(Refusal::Meter)?
            .check_start(&self.limits.budgets, ask.person, now)
            .map_err(Refusal::Budget)?;
        let max = self.limits.max_running;
        if self.listed().count() as u64 >= max {
            return Err(Refusal::MaxRunning(max));
        }
        checks.verdict()?;
        Ok(Start::Make)
    }

    /// Asks for a start (behaviours 51–53). After [`Start::Make`] the workspace is in the list on
    /// the disk. `meter` is `None` when use cannot be recorded, which refuses.
    pub fn start(
        &mut self,
        ask: Ask<'_>,
        checks: &Checks,
        meter: Option<&mut Meter>,
        now: u64,
    ) -> Result<Start, Refusal> {
        let would = self.would_start(&ask, checks, meter, now)?;
        if !matches!(would, Start::Make) {
            return Ok(would);
        }
        let entry = Entry {
            id: ask.id.into(),
            project: ask.project.into(),
            starter: ask.person.into(),
            build: self.build.clone(),
            vcpus: self.limits.vcpus,
            memory_mib: self.limits.memory_mib,
            started: now,
            charged: now,
            engine: self.limits.engine.clone(),
        };
        let starting = (State::Starting, Some(self.limits.live(entry, now)));
        let before = self.projects.insert(ask.project.into(), starting);
        if let Err(why) = self.save() {
            let before = before.unwrap_or_default();
            self.projects.insert(ask.project.into(), before);
            return Err(Refusal::List(why));
        }
        Ok(Start::Make)
    }

    fn may_run(&self, role: Role) -> Result<(), Refusal> {
        let allowed = role.min(self.limits.max_role) >= Role::Runner;
        allowed.then_some(()).ok_or(Refusal::Role)
    }

    /// The inner backend answered its hello, or a listed workspace passed its check. `false`: it
    /// was told to stop meanwhile, and the caller goes on with that.
    pub fn running(&mut self, project: &str, now: u64) -> bool {
        match self.projects.get_mut(project) {
            Some((state @ (State::Starting | State::Checking), Some(live))) => {
                *state = State::Running;
                // The idle time does not run while the start does.
                live.clock.observe(Activity::Input, now);
                true
            }
            _ => false,
        }
    }

    /// Begins a stop; `false` when nothing exists or a stop is under way.
    pub fn stop(&mut self, project: &str, cause: Cause) -> bool {
        match self.projects.get_mut(project) {
            Some((State::Stopping(_), _) | (_, None)) | None => false,
            Some((state, _)) => {
                *state = State::Stopping(cause);
                true
            }
        }
    }

    /// The disk of the data folder is nearly full, or does not say so: begins a stop of every workspace
    /// that starts or runs and names them (behaviour 74). Whose files fill it is not known, and on a full
    /// disk neither the audit log nor the use of any project could be written.
    pub fn stop_for_disk(&mut self) -> Vec<String> {
        let mut stopped = Vec::new();
        for (project, (state, live)) in &mut self.projects {
            if live.is_some() && matches!(state, State::Starting | State::Running) {
                *state = State::Stopping(Cause::Disk);
                stopped.push(project.clone());
            }
        }
        stopped
    }

    /// `container.stop` of a person, which needs `run` too (behaviour 52).
    pub fn stop_by(&mut self, project: &str, person: &str, role: Role) -> Result<bool, Refusal> {
        self.may_run(role)?;
        Ok(self.stop(project, Cause::Person(person.into())))
    }

    /// The inner backend of a running workspace crashed: whether the caller starts it again. The
    /// third time within 10 minutes stops the workspace (behaviour 70).
    pub fn crashed(&mut self, project: &str, now: u64) -> bool {
        let Some((State::Running, Some(live))) = self.projects.get_mut(project) else {
            return false;
        };
        live.crashes
            .retain(|at| now.saturating_sub(*at) <= CRASH_SECONDS);
        live.crashes.push(now);
        let again = live.crashes.len() < 3;
        if !again {
            self.stop(project, Cause::Crashes);
        }
        again
    }

    /// The engine does not answer: `failed`, but not assumed gone. It stays listed and charged, and
    /// the project gets no second one until [`Self::gone`] (behaviour 74).
    pub fn unreachable(&mut self, project: &str, why: &str) {
        if let Some((state, Some(_))) = self.projects.get_mut(project) {
            *state = State::Failed(why.into());
        }
    }

    /// The container is known to be gone since `at`: after a stop, a failed start or by itself, the
    /// last two with their reason. It is charged up to then; an error says what was not written.
    pub fn gone(
        &mut self,
        project: &str,
        failure: Option<String>,
        meter: Option<&mut Meter>,
        at: u64,
    ) -> Result<(), String> {
        let Some((state, slot)) = self.projects.get_mut(project) else {
            return Ok(());
        };
        let Some(mut live) = slot.take() else {
            return Ok(());
        };
        *state = failure.map_or(State::Stopped, State::Failed);
        let metered = meter.map(|m| live.charge(m, &self.limits.budgets, at));
        self.save()?;
        metered
            .map(|_| ())
            .ok_or("its last use is not recorded".into())
    }

    fn save(&self) -> Result<(), String> {
        let entries: Vec<_> = self.listed().map(|(entry, _)| entry).collect();
        running::save(&self.file, &entries, &self.agents)
    }
}

impl Limits {
    /// A workspace whose idle time begins `now` and whose runtime began at its start.
    fn live(&self, entry: Entry, now: u64) -> Live {
        let mut clock = IdleClock::new(entry.started, self.idle_minutes, self.max_hours);
        clock.observe(Activity::Input, now);
        Live {
            entry,
            crashes: Vec::new(),
            clock,
            told: [0; 2],
        }
    }
}

impl Live {
    /// Charges the starter for the time since the last charge, in samples of at most a minute
    /// (behaviours 19, 69).
    fn charge(&mut self, meter: &mut Meter, budgets: &Budgets, now: u64) -> Vec<BudgetEvent> {
        let e = &mut self.entry;
        let size = (e.vcpus, e.memory_mib);
        charge(
            &mut e.charged,
            (&e.starter, &e.project),
            size,
            (meter, budgets),
            now,
        )
    }
}

/// Charges `person` for a container of the project from `charged` on, which is `now` afterwards.
fn charge(
    charged: &mut u64,
    (person, project): (&str, &str),
    (vcpus, mem_mib): (u64, u64),
    (meter, budgets): (&mut Meter, &Budgets),
    now: u64,
) -> Vec<BudgetEvent> {
    let mut events = Vec::new();
    let mut at = (*charged).max(now.saturating_sub(MAX_GAP));
    while at < now {
        let seconds = (now - at).min(60);
        at += seconds;
        let sample = Sample {
            person: person.to_owned(),
            workspace: project.to_owned(),
            vcpus,
            mem_mib,
            seconds,
            at,
        };
        events.extend(meter.record(budgets, &sample));
    }
    *charged = (*charged).max(now);
    events
}

#[cfg(all(test, unix))]
mod tests;
