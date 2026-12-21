//! The provider control plane of stage 2 (SPEC-0386 behaviours 37–42): a declarative reconcile
//! loop over a VM driver, with warm snapshots per organisation, reseeding after every restore,
//! budgets and idling. It holds no project content and no session key (ADR-0045 B3).

use std::collections::BTreeMap;

use crate::{
    activity::{Activity, IdleClock, SuspendReason},
    budget::{BudgetEvent, Meter, Sample},
    org::{Budgets, OrgId},
};

/// A VM of the driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct VmId(pub u64);

/// A snapshot of the driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotId(pub u64);

/// The only calls the control plane makes (behaviour 38). Real drivers start one microVM per
/// workspace; a driver must refuse to restore a snapshot into another organisation.
pub trait VmDriver {
    /// Boots a fresh VM of `image` (a digest) for `org`.
    fn boot_fresh(
        &mut self,
        org: &OrgId,
        image: &str,
        vcpus: u64,
        mem_mib: u64,
    ) -> Result<VmId, String>;
    /// Snapshots a VM right after its fresh boot and index build, before any session (warm).
    fn mark_warm(&mut self, vm: VmId) -> Result<SnapshotId, String>;
    /// Snapshots a VM's state for a suspend.
    fn snapshot(&mut self, vm: VmId) -> Result<SnapshotId, String>;
    /// Restores a snapshot of `org` into a new VM.
    fn restore(&mut self, org: &OrgId, snapshot: SnapshotId) -> Result<VmId, String>;
    /// Gives a VM a new random seed, VM generation id and host keys.
    fn reseed(&mut self, vm: VmId) -> Result<(), String>;
    /// Stops a VM.
    fn stop(&mut self, vm: VmId) -> Result<(), String>;
    /// Destroys a VM.
    fn destroy(&mut self, vm: VmId) -> Result<(), String>;
}

/// What a workspace should be (behaviour 37).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Desired {
    /// The organisation.
    pub org: OrgId,
    /// The person.
    pub person: String,
    /// The base image digest.
    pub image: String,
    /// vCPUs.
    pub vcpus: u64,
    /// Memory in MiB.
    pub mem_mib: u64,
    /// Running or stopped.
    pub running: bool,
}

/// What a reconcile step did (behaviour 37).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Booted fresh and took the organisation's warm snapshot.
    BootedFresh(String),
    /// Restored the organisation's warm snapshot and reseeded it.
    RestoredWarm(String),
    /// Resumed its own suspend snapshot and reseeded it.
    Resumed(String),
    /// Reseeding failed: the VM was destroyed (a warm snapshot is dropped, a suspend snapshot kept).
    ReseedFailed(String),
    /// Snapshotted and stopped.
    Suspended(String, Why),
    /// Stopped as desired.
    Stopped(String),
    /// Not started, with the reason.
    Refused(String, String),
    /// A driver call failed.
    Failed(String, String),
}

/// Why a workspace was suspended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// No real activity, or the maximum runtime.
    Idle(SuspendReason),
    /// A budget reached its limit.
    Budget,
}

struct Workspace {
    desired: Desired,
    vm: Option<VmId>,
    suspended: Option<SnapshotId>,
    clock: Option<IdleClock>,
    over_budget: bool,
}

struct Warm {
    snapshot: SnapshotId,
    taken: u64,
}

/// Lifetime of a warm snapshot (behaviour 39).
pub const WARM_TTL: u64 = 24 * 3600;

/// One control plane over one driver.
pub struct ControlPlane<D> {
    driver: D,
    budgets: BTreeMap<OrgId, Budgets>,
    meters: BTreeMap<OrgId, Meter>,
    workspaces: BTreeMap<String, Workspace>,
    warm: BTreeMap<(OrgId, String), Warm>,
    idle_minutes: u64,
    max_hours: u64,
}

impl<D: VmDriver> ControlPlane<D> {
    /// A control plane with the idle and runtime limits of SPEC-0386 behaviour 9.
    pub fn new(driver: D, idle_minutes: u64, max_hours: u64) -> Self {
        Self {
            driver,
            budgets: BTreeMap::new(),
            meters: BTreeMap::new(),
            workspaces: BTreeMap::new(),
            warm: BTreeMap::new(),
            idle_minutes,
            max_hours,
        }
    }

    /// The driver, for inspection.
    pub fn driver(&self) -> &D {
        &self.driver
    }

    /// Sets an organisation's budgets; stage 2 refuses a start without them (behaviour 20).
    pub fn set_budgets(&mut self, org: OrgId, budgets: Budgets) {
        self.budgets.insert(org, budgets);
    }

    /// Sets what a workspace should be.
    pub fn desire(&mut self, workspace: &str, desired: Desired) {
        match self.workspaces.get_mut(workspace) {
            Some(w) => w.desired = desired,
            None => {
                let w = Workspace {
                    desired,
                    vm: None,
                    suspended: None,
                    clock: None,
                    over_budget: false,
                };
                self.workspaces.insert(workspace.to_owned(), w);
            }
        }
    }

    /// Notes an activity of a running workspace (behaviours 26–27).
    pub fn observe(&mut self, workspace: &str, activity: Activity, at: u64) {
        if let Some(c) = self
            .workspaces
            .get_mut(workspace)
            .and_then(|w| w.clock.as_mut())
        {
            c.observe(activity, at);
        }
    }

    /// Meters every running workspace for `seconds` and marks those over a budget (behaviours 19, 23).
    pub fn meter(&mut self, seconds: u64, at: u64) {
        let mut over = Vec::new();
        for (name, w) in &self.workspaces {
            if w.vm.is_none() {
                continue;
            }
            let d = &w.desired;
            let budgets = self.budgets.get(&d.org).copied().unwrap_or_default();
            let sample = Sample {
                person: d.person.clone(),
                workspace: name.clone(),
                vcpus: d.vcpus,
                mem_mib: d.mem_mib,
                seconds,
                at,
            };
            for ev in self
                .meters
                .entry(d.org.clone())
                .or_default()
                .record(&budgets, &sample)
            {
                if let BudgetEvent::Exhausted(_, _, names) = ev {
                    over.extend(names);
                }
            }
        }
        for name in over {
            if let Some(w) = self.workspaces.get_mut(&name) {
                w.over_budget = true;
            }
        }
    }

    /// One reconcile step at `now`: performs and reports what closes the difference (behaviour 37).
    pub fn reconcile(&mut self, now: u64) -> Vec<Action> {
        self.warm
            .retain(|_, w| now.saturating_sub(w.taken) < WARM_TTL);
        let names: Vec<String> = self.workspaces.keys().cloned().collect();
        let mut actions = Vec::new();
        for name in names {
            self.reconcile_one(&name, now, &mut actions);
        }
        actions
    }

    fn reconcile_one(&mut self, name: &str, now: u64, actions: &mut Vec<Action>) {
        let Some(w) = self.workspaces.get(name) else {
            return;
        };
        let (running, vm) = (w.desired.running, w.vm);
        let due = w.clock.and_then(|c| c.due(now)).map(Why::Idle);
        let why = if w.over_budget {
            Some(Why::Budget)
        } else {
            due
        };
        match (running, vm, why) {
            (true, Some(vm), Some(why)) => self.suspend(name, vm, why, actions),
            (false, Some(vm), _) => match self.driver.stop(vm) {
                Ok(()) => {
                    let w = self.workspaces.get_mut(name).expect("known");
                    (w.vm, w.clock) = (None, None);
                    actions.push(Action::Stopped(name.to_owned()));
                }
                Err(e) => actions.push(Action::Failed(name.to_owned(), e)),
            },
            (true, None, _) => self.start(name, now, actions),
            _ => {}
        }
    }

    fn suspend(&mut self, name: &str, vm: VmId, why: Why, actions: &mut Vec<Action>) {
        let snap = match self
            .driver
            .snapshot(vm)
            .and_then(|s| self.driver.stop(vm).map(|()| s))
        {
            Ok(s) => s,
            Err(e) => return actions.push(Action::Failed(name.to_owned(), e)),
        };
        let w = self.workspaces.get_mut(name).expect("known");
        (w.vm, w.clock, w.suspended, w.over_budget) = (None, None, Some(snap), false);
        // A suspended workspace stays wanted; it resumes when asked again, never deleted.
        w.desired.running = false;
        actions.push(Action::Suspended(name.to_owned(), why));
    }

    fn start(&mut self, name: &str, now: u64, actions: &mut Vec<Action>) {
        let w = &self.workspaces[name];
        let d = w.desired.clone();
        let suspended = w.suspended;
        let Some(budgets) = self
            .budgets
            .get(&d.org)
            .copied()
            .filter(|b| !b.is_unlimited())
        else {
            return actions.push(Action::Refused(
                name.to_owned(),
                "budget: the organisation has no compute budget".into(),
            ));
        };
        if let Err(e) = self
            .meters
            .entry(d.org.clone())
            .or_default()
            .check_start(&budgets, &d.person, now)
        {
            return actions.push(Action::Refused(name.to_owned(), e.to_string()));
        }
        let key = (d.org.clone(), d.image.clone());
        let (restored, done) = if let Some(snap) = suspended {
            (
                self.driver.restore(&d.org, snap),
                Action::Resumed(name.to_owned()),
            )
        } else if let Some(warm) = self.warm.get(&key) {
            (
                self.driver.restore(&d.org, warm.snapshot),
                Action::RestoredWarm(name.to_owned()),
            )
        } else {
            let booted = self.driver.boot_fresh(&d.org, &d.image, d.vcpus, d.mem_mib);
            let vm = match booted {
                Ok(vm) => vm,
                Err(e) => return actions.push(Action::Failed(name.to_owned(), e)),
            };
            match self.driver.mark_warm(vm) {
                Ok(snapshot) => {
                    self.warm.insert(
                        key,
                        Warm {
                            snapshot,
                            taken: now,
                        },
                    );
                }
                Err(e) => actions.push(Action::Failed(name.to_owned(), e)),
            }
            self.running(name, vm, now);
            return actions.push(Action::BootedFresh(name.to_owned()));
        };
        let vm = match restored {
            Ok(vm) => vm,
            Err(e) => return actions.push(Action::Failed(name.to_owned(), e)),
        };
        if self.driver.reseed(vm).is_err() {
            let _ = self.driver.destroy(vm);
            // A warm snapshot is not trusted again, so the next step boots fresh; a suspend
            // snapshot holds the person's work and is kept for the next try.
            if suspended.is_none() {
                self.warm.remove(&key);
            }
            return actions.push(Action::ReseedFailed(name.to_owned()));
        }
        self.workspaces.get_mut(name).expect("known").suspended = None;
        self.running(name, vm, now);
        actions.push(done);
    }

    fn running(&mut self, name: &str, vm: VmId, now: u64) {
        let (idle, max) = (self.idle_minutes, self.max_hours);
        let w = self.workspaces.get_mut(name).expect("known");
        (w.vm, w.clock) = (Some(vm), Some(IdleClock::new(now, idle, max)));
    }
}

#[cfg(test)]
mod tests;
