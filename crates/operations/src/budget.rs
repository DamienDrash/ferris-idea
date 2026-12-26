//! Compute metering, monthly budgets with hard limits and the statement (SPEC-0386 behaviours
//! 19–25). Usage is allocated vCPUs and memory times wall time; nothing leaves the operator.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use crate::{month::Month, org::Budgets};

/// One metering sample of a running workspace (behaviour 19).
#[derive(Clone, Debug)]
pub struct Sample {
    /// The person the workspace belongs to.
    pub person: String,
    /// The workspace.
    pub workspace: String,
    /// Allocated vCPUs.
    pub vcpus: u64,
    /// Allocated memory in MiB.
    pub mem_mib: u64,
    /// Seconds since the last sample, at most 60.
    pub seconds: u64,
    /// The time of the sample in Unix seconds.
    pub at: u64,
}

/// Use of one workspace in a month.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// vCPU-seconds.
    pub vcpu_seconds: u64,
    /// MiB-seconds of memory.
    pub mib_seconds: u64,
}

/// Whose budget.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    /// The organisation's.
    Organisation,
    /// One person's.
    Person(String),
}

/// Which resource of a budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Resource {
    /// vCPU-hours.
    Vcpu,
    /// GiB-hours of memory.
    Memory,
}

/// What a sample caused (behaviours 22–23).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetEvent {
    /// The budget passed 80 %, once a month.
    Warning(Scope, Resource),
    /// The budget is used up: suspend these workspaces.
    Exhausted(Scope, Resource, Vec<String>),
}

/// A refused start (behaviour 21).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetRefusal {
    /// The exhausted budget.
    pub scope: Scope,
    /// Its resource.
    pub resource: Resource,
    /// The month in which it starts again.
    pub resets: Month,
}

impl fmt::Display for BudgetRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let whose = match &self.scope {
            Scope::Organisation => "the organisation's".to_owned(),
            Scope::Person(p) => format!("{p}'s"),
        };
        let what = match self.resource {
            Resource::Vcpu => "vCPU-hours",
            Resource::Memory => "GiB-hours",
        };
        write!(
            f,
            "budget: {whose} {what} for this month are used up; they start again on {}-01 (UTC)",
            self.resets
        )
    }
}

/// Prices of an operator (behaviour 24), in cents.
#[derive(Clone, Copy, Debug)]
pub struct Prices {
    /// Per seat and month.
    pub seat: u64,
    /// Per vCPU-hour.
    pub vcpu_hour: u64,
    /// Per GiB-hour.
    pub gib_hour: u64,
}

/// Use by person and workspace.
pub(crate) type Rows = BTreeMap<(String, String), Usage>;

/// The meter of one organisation for the current month.
#[derive(Clone, Debug, Default)]
pub struct Meter {
    pub(crate) month: Option<Month>,
    pub(crate) rows: Rows,
    pub(crate) warned: BTreeSet<(Scope, Resource)>,
    /// Months that ended since the use was last written, oldest first.
    pub(crate) ended: Vec<(Month, Rows)>,
    exhausted: BTreeSet<(Scope, Resource)>,
}

const HOUR: u64 = 3600;

impl Meter {
    fn roll(&mut self, at: u64) {
        let now = Month::of(at);
        // Only forwards: a late sample, or a clock set back, never gives a used-up budget again.
        if self.month < Some(now) {
            let mut ended = std::mem::take(&mut self.ended);
            if let Some(month) = self.month.filter(|_| !self.rows.is_empty()) {
                ended.push((month, std::mem::take(&mut self.rows)));
            }
            *self = Self {
                month: Some(now),
                ended,
                ..Self::default()
            };
        }
    }

    /// Begins the month of `at`, if it is a later one.
    pub fn begin(&mut self, at: u64) {
        self.roll(at);
    }

    fn used(&self, scope: &Scope) -> Usage {
        self.rows
            .iter()
            .filter(|((p, _), _)| {
                matches!(scope, Scope::Organisation) || *scope == Scope::Person(p.clone())
            })
            .fold(Usage::default(), |a, (_, u)| Usage {
                vcpu_seconds: a.vcpu_seconds + u.vcpu_seconds,
                mib_seconds: a.mib_seconds + u.mib_seconds,
            })
    }

    /// Per resource: (used, limit) in the meter's units, for the limits that are set.
    fn limits(&self, budgets: &Budgets, scope: &Scope) -> Vec<(Resource, u64, u64)> {
        let used = self.used(scope);
        let (vcpu, gib) = match scope {
            Scope::Organisation => (budgets.vcpu_hours, budgets.gib_hours),
            Scope::Person(_) => (budgets.vcpu_hours_per_person, budgets.gib_hours_per_person),
        };
        let mut out = Vec::new();
        if let Some(h) = vcpu {
            out.push((Resource::Vcpu, used.vcpu_seconds, h.saturating_mul(HOUR)));
        }
        if let Some(h) = gib {
            out.push((
                Resource::Memory,
                used.mib_seconds,
                h.saturating_mul(HOUR * 1024),
            ));
        }
        out
    }

    /// What all people together used of `workspace` in the month of `now`.
    pub fn used_by(&self, workspace: &str, now: u64) -> Usage {
        let current = self.month >= Some(Month::of(now));
        let rows = self
            .rows
            .iter()
            .filter(|((_, w), _)| current && w == workspace);
        rows.fold(Usage::default(), |a, (_, u)| Usage {
            vcpu_seconds: a.vcpu_seconds + u.vcpu_seconds,
            mib_seconds: a.mib_seconds + u.mib_seconds,
        })
    }

    /// What `person` used of `workspace` this month.
    pub fn usage(&self, person: &str, workspace: &str) -> Usage {
        let row = (person.to_owned(), workspace.to_owned());
        self.rows.get(&row).copied().unwrap_or_default()
    }

    /// Refuses a start when the organisation's or the person's budget is used up (behaviour 21).
    pub fn check_start(
        &mut self,
        budgets: &Budgets,
        person: &str,
        at: u64,
    ) -> Result<(), BudgetRefusal> {
        self.roll(at);
        for scope in [Scope::Organisation, Scope::Person(person.to_owned())] {
            for (resource, used, limit) in self.limits(budgets, &scope) {
                if used >= limit {
                    return Err(BudgetRefusal {
                        scope,
                        resource,
                        resets: Month::of(at).next(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Adds a sample and returns the warnings and hard limits it reached (behaviours 19, 22, 23).
    pub fn record(&mut self, budgets: &Budgets, s: &Sample) -> Vec<BudgetEvent> {
        self.roll(s.at);
        let seconds = s.seconds.min(60);
        let row = self
            .rows
            .entry((s.person.clone(), s.workspace.clone()))
            .or_default();
        row.vcpu_seconds = row
            .vcpu_seconds
            .saturating_add(s.vcpus.saturating_mul(seconds));
        row.mib_seconds = row
            .mib_seconds
            .saturating_add(s.mem_mib.saturating_mul(seconds));
        let mut events = Vec::new();
        for scope in [Scope::Organisation, Scope::Person(s.person.clone())] {
            for (resource, used, limit) in self.limits(budgets, &scope) {
                let key = (scope.clone(), resource);
                if used >= limit && self.exhausted.insert(key.clone()) {
                    let workspaces = self
                        .rows
                        .keys()
                        .filter(|(p, _)| {
                            matches!(scope, Scope::Organisation)
                                || scope == Scope::Person(p.clone())
                        })
                        .map(|(_, w)| w.clone())
                        .collect();
                    events.push(BudgetEvent::Exhausted(scope.clone(), resource, workspaces));
                } else if used.saturating_mul(5) >= limit.saturating_mul(4)
                    && self.warned.insert(key)
                {
                    events.push(BudgetEvent::Warning(scope.clone(), resource));
                }
            }
        }
        events
    }

    /// The month's statement (behaviour 24).
    pub fn statement(&self, seats: u64, prices: Option<Prices>) -> Vec<String> {
        let mut out = Vec::new();
        let mut total = 0u64;
        for ((person, workspace), u) in &self.rows {
            let mut line = format!(
                "{person} {workspace}: {} vCPU-hours, {} GiB-hours",
                thousandths(u.vcpu_seconds, HOUR),
                thousandths(u.mib_seconds, HOUR * 1024)
            );
            if let Some(p) = prices {
                let cents = ceil_div(
                    u128::from(u.vcpu_seconds) * u128::from(p.vcpu_hour),
                    u128::from(HOUR),
                ) + ceil_div(
                    u128::from(u.mib_seconds) * u128::from(p.gib_hour),
                    u128::from(HOUR * 1024),
                );
                let cents = u64::try_from(cents).unwrap_or(u64::MAX);
                total = total.saturating_add(cents);
                line.push_str(&format!(" = {}", money(cents)));
            }
            out.push(line);
        }
        let mut seats_line = format!("seats: {seats}");
        if let Some(p) = prices {
            let cents = seats.saturating_mul(p.seat);
            total = total.saturating_add(cents);
            seats_line.push_str(&format!(" = {}", money(cents)));
            out.push(seats_line);
            out.push(format!(
                "total: {} (seats × seat price + vCPU-hours × price + GiB-hours × price)",
                money(total)
            ));
        } else {
            out.push(seats_line);
        }
        out
    }
}

fn ceil_div(a: u128, b: u128) -> u128 {
    a.div_ceil(b)
}

/// `n / unit` with three decimals, rounded down.
fn thousandths(n: u64, unit: u64) -> String {
    let milli = u128::from(n) * 1000 / u128::from(unit);
    format!("{}.{:03}", milli / 1000, milli % 1000)
}

fn money(cents: u64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEC: u64 = 1_798_000_000;

    fn sample(person: &str, workspace: &str, seconds: u64) -> Sample {
        Sample {
            person: person.into(),
            workspace: workspace.into(),
            vcpus: 2,
            mem_mib: 4096,
            seconds,
            at: DEC,
        }
    }

    /// SPEC-0386 AK-6.
    #[test]
    fn budgets_warn_once_stop_at_the_limit_and_start_again_next_month() {
        let budgets = Budgets {
            vcpu_hours: Some(10),
            vcpu_hours_per_person: Some(1),
            ..Budgets::default()
        };
        let mut m = Meter::default();
        m.check_start(&budgets, "ann", DEC).expect("nothing used");
        // 2 vCPUs × 60 s = 120 vCPU-s a sample; the person's 3600 vCPU-s are 80 % after 24 samples.
        let mut events = Vec::new();
        for _ in 0..24 {
            events.extend(m.record(&budgets, &sample("ann", "ws-1", 60)));
        }
        assert_eq!(
            events,
            [BudgetEvent::Warning(
                Scope::Person("ann".into()),
                Resource::Vcpu
            )]
        );
        let mut events = Vec::new();
        for _ in 0..6 {
            events.extend(m.record(&budgets, &sample("ann", "ws-1", 60)));
        }
        assert_eq!(
            events,
            [BudgetEvent::Exhausted(
                Scope::Person("ann".into()),
                Resource::Vcpu,
                vec!["ws-1".into()]
            )]
        );
        let e = m.check_start(&budgets, "ann", DEC).expect_err("used up");
        assert_eq!(
            e.to_string(),
            "budget: ann's vCPU-hours for this month are used up; they start again on 2027-01-01 (UTC)"
        );
        m.check_start(&budgets, "bob", DEC)
            .expect("bob has his own budget");
        assert!(
            m.record(&budgets, &sample("ann", "ws-1", 60)).is_empty(),
            "exhausted is said once"
        );
        m.check_start(&budgets, "ann", DEC + 31 * 86_400)
            .expect("a new month starts at zero");
    }

    /// SPEC-0386 AK-6: the organisation's budget covers everyone's workspaces.
    #[test]
    fn the_organisations_memory_budget_names_every_workspace() {
        let budgets = Budgets {
            gib_hours: Some(1),
            ..Budgets::default()
        };
        let mut m = Meter::default();
        let mut events = Vec::new();
        // 4 GiB × 60 s = 240 GiB-s a sample; 3600 GiB-s after 15 samples.
        for i in 0..15 {
            events.extend(m.record(
                &budgets,
                &sample(
                    if i % 2 == 0 { "ann" } else { "bob" },
                    if i % 2 == 0 { "a" } else { "b" },
                    600,
                ),
            ));
        }
        let last = events.last().expect("events");
        assert_eq!(
            *last,
            BudgetEvent::Exhausted(
                Scope::Organisation,
                Resource::Memory,
                vec!["a".into(), "b".into()]
            )
        );
        assert!(m.check_start(&budgets, "cid", DEC).is_err());
    }

    /// SPEC-0386 AK-6: every line rounds up to a cent and shows the formula.
    #[test]
    fn the_statement_rounds_each_line_up_to_a_cent() {
        let mut m = Meter::default();
        m.record(
            &Budgets::default(),
            &Sample {
                vcpus: 1,
                mem_mib: 1024,
                seconds: 1,
                ..sample("ann", "ws", 0)
            },
        );
        let plain = m.statement(1, None);
        assert_eq!(
            plain,
            ["ann ws: 0.000 vCPU-hours, 0.000 GiB-hours", "seats: 1"]
        );
        let priced = m.statement(
            2,
            Some(Prices {
                seat: 1500,
                vcpu_hour: 4,
                gib_hour: 1,
            }),
        );
        assert_eq!(
            priced[0],
            "ann ws: 0.000 vCPU-hours, 0.000 GiB-hours = 0.02"
        );
        assert_eq!(priced[1], "seats: 2 = 30.00");
        assert!(
            priced[2].starts_with("total: 30.02 (seats × seat price"),
            "{priced:?}"
        );
    }
}
