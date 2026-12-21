//! Costs and test runs of an item (`SPEC-0352` v8 behaviours 121–124): its `agent-session` links
//! resolve to the sessions of the session history (`SPEC-0344`) and their `cost` lines, its
//! `test-run` links to the runs of the test history (`SPEC-0088` behaviour 9). Currencies are
//! never converted, estimates never added to prices, and what is not known is said, never zero.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use super::{Item, LinkKind, parse_rfc3339, rfc3339};
use crate::session_history::{self as history, Event as HistoryEvent};
use crate::test_history;

/// What a session tells about a link that cannot be resolved (behaviour 121).
pub const NO_SESSION: &str = "not in the session history";
/// What a run tells about a link that cannot be resolved (behaviour 123).
pub const NO_RUN: &str = "not in the test history";
/// The time of a `test-run` link that names the newest run when written (behaviour 123).
pub const LAST: &str = "last";

/// The cost lines of one currency, summed apart by kind (behaviour 121), in micro-units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Money {
    /// Lines with a price Ferris IDEA knows.
    pub priced: u64,
    /// Lines the agent estimated (`SPEC-0344` v5).
    pub estimated: u64,
    /// Lines the agent reported as not billed.
    pub unbilled: u64,
}

impl Money {
    fn add(&mut self, o: Money) {
        self.priced = self.priced.saturating_add(o.priced);
        self.estimated = self.estimated.saturating_add(o.estimated);
        self.unbilled = self.unbilled.saturating_add(o.unbilled);
    }
}

/// What one session cost (behaviour 121).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SessionCost {
    /// The session's id.
    pub id: String,
    /// The client's name and version.
    pub client: String,
    /// When it started, RFC 3339.
    pub started: String,
    /// Its tool calls.
    pub tool_calls: u64,
    /// Calls that ended with an error.
    pub errors: u64,
    /// Per currency.
    pub cost: BTreeMap<String, Money>,
    /// Cost lines without a price.
    pub unpriced: u64,
}

/// The outcome of one test run (behaviour 123).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RunResult {
    /// The configuration.
    pub configuration: String,
    /// When it finished, RFC 3339.
    pub finished: String,
    /// Tests that passed.
    pub passed: usize,
    /// Tests that failed or ended with an error.
    pub failed: usize,
    /// Tests skipped or ignored.
    pub ignored: usize,
    /// Seconds, when every top suite says.
    pub duration: Option<f64>,
}

/// A link resolved, or why not (behaviour 124).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolved<T> {
    /// The numbers.
    Resolved(T),
    /// The reason.
    Missing(String),
}

/// An item's costs and test runs (behaviour 124).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ItemCosts {
    /// Summed over the resolved sessions, per currency.
    pub cost: BTreeMap<String, Money>,
    /// Cost lines without a price, over the resolved sessions.
    pub unpriced: u64,
    /// Resolved sessions.
    pub sessions: usize,
    /// Each `agent-session` link whose target is a session id, by target.
    pub session_links: Vec<(String, Resolved<SessionCost>)>,
    /// Each `test-run` link, by target.
    pub run_links: Vec<(String, Resolved<RunResult>)>,
}

impl ItemCosts {
    /// Whether the item has any link of the two kinds (behaviour 124).
    pub fn is_empty(&self) -> bool {
        self.session_links.is_empty() && self.run_links.is_empty()
    }
}

/// Splits a `test-run` target at its last `@` into the configuration and the time (behaviour 123).
pub fn split_run(target: &str) -> Option<(&str, &str)> {
    let (config, time) = target.rsplit_once('@')?;
    (!config.is_empty() && !time.is_empty()).then_some((config, time))
}

/// The target a `<configuration>@last` link is written as: the newest run of the configuration
/// in the test history `dir` of the workspace `root` (behaviour 123). Other targets are kept.
pub fn resolve_last(target: &str, dir: &Path, root: &Path) -> Result<String, String> {
    match split_run(target) {
        Some((config, LAST)) => test_history::load_history(dir, root, config)
            .first()
            .map(|e| format!("{config}@{}", rfc3339(e.time)))
            .ok_or_else(|| format!("the test history has no run of `{config}`")),
        _ => Ok(target.to_owned()),
    }
}

/// What one session of the history `dir` of the workspace `root` cost (behaviour 121).
pub fn session_cost(dir: &Path, root: &Path, id: &str) -> Result<SessionCost, String> {
    let page = history::read_session(dir, root, id, 0, usize::MAX, &["cost".to_owned()])
        .map_err(|_| NO_SESSION.to_owned())?;
    let s = &page.session;
    let mut out = SessionCost {
        id: id.to_owned(),
        client: s.client.clone(),
        started: rfc3339(s.started / 1000),
        tool_calls: s.tool_calls,
        errors: s.errors,
        ..SessionCost::default()
    };
    for line in page.lines {
        let HistoryEvent::Cost {
            cost_micros,
            currency,
            estimate,
            billed,
            ..
        } = line.line.event
        else {
            continue;
        };
        let (Some(micros), Some(currency)) = (cost_micros, currency) else {
            out.unpriced += 1;
            continue;
        };
        let mut m = Money::default();
        if billed == Some(false) {
            m.unbilled = micros;
        } else if estimate {
            m.estimated = micros;
        } else {
            m.priced = micros;
        }
        out.cost.entry(currency).or_default().add(m);
    }
    Ok(out)
}

/// The run `target` names in the test history `dir` of the workspace `root` (behaviour 123).
pub fn run_result(dir: &Path, root: &Path, target: &str) -> Result<RunResult, String> {
    let (config, time) = split_run(target).ok_or_else(|| NO_RUN.to_owned())?;
    let time = parse_rfc3339(time).ok_or_else(|| NO_RUN.to_owned())?;
    let entry = test_history::load_history(dir, root, config)
        .into_iter()
        .find(|e| e.time == time)
        .ok_or_else(|| NO_RUN.to_owned())?;
    let t = entry.report.totals;
    let durations: Option<Vec<f64>> = entry.report.suites.iter().map(|s| s.duration).collect();
    Ok(RunResult {
        configuration: config.to_owned(),
        finished: rfc3339(time),
        passed: t.passed,
        failed: t.failed + t.errors,
        ignored: t.skipped,
        duration: durations.filter(|d| !d.is_empty()).map(|d| d.iter().sum()),
    })
}

/// The costs and test runs of `item` from the session history `sessions` and the test history
/// `runs` of the workspace `root` (behaviours 121–124); `None` folders resolve nothing.
pub fn item_costs(
    item: &Item,
    sessions: Option<&Path>,
    runs: Option<&Path>,
    root: &Path,
) -> ItemCosts {
    let mut out = ItemCosts::default();
    for l in &item.links {
        match l.kind {
            LinkKind::AgentSession if history::valid_id(&l.target) => {
                let r = sessions
                    .ok_or_else(|| NO_SESSION.to_owned())
                    .and_then(|d| session_cost(d, root, &l.target));
                match r {
                    Ok(s) => {
                        for (c, m) in &s.cost {
                            out.cost.entry(c.clone()).or_default().add(*m);
                        }
                        out.unpriced += s.unpriced;
                        out.sessions += 1;
                        out.session_links
                            .push((l.target.clone(), Resolved::Resolved(s)));
                    }
                    Err(e) => out
                        .session_links
                        .push((l.target.clone(), Resolved::Missing(e))),
                }
            }
            LinkKind::TestRun => {
                let r = runs
                    .ok_or_else(|| NO_RUN.to_owned())
                    .and_then(|d| run_result(d, root, &l.target));
                out.run_links.push((
                    l.target.clone(),
                    match r {
                        Ok(r) => Resolved::Resolved(r),
                        Err(e) => Resolved::Missing(e),
                    },
                ));
            }
            _ => {}
        }
    }
    out
}

/// Micro-units as an amount with two decimals, rounded half up: `USD 1.23` (behaviour 124).
pub fn amount(currency: &str, micros: u64) -> String {
    let cents = micros.saturating_add(5_000) / 10_000;
    format!("{currency} {}.{:02}", cents / 100, cents % 100)
}

/// The Cost and tests section in words, one line each (behaviour 124); empty without links of
/// the two kinds. A value that is not known is never written as zero.
pub fn lines(c: &ItemCosts) -> Vec<String> {
    let mut out = Vec::new();
    let sessions = |n: usize| {
        if n == 1 {
            "1 session".to_owned()
        } else {
            format!("{n} sessions")
        }
    };
    if !c.session_links.is_empty() {
        let mut parts: Vec<String> = Vec::new();
        for (cur, m) in &c.cost {
            for (micros, what) in [
                (m.priced, ""),
                (m.estimated, " estimated"),
                (m.unbilled, " not billed"),
            ] {
                if micros > 0 {
                    parts.push(format!("{}{what}", amount(cur, micros)));
                }
            }
        }
        let mut line = if c.sessions == 0 {
            "No linked session is in the session history".to_owned()
        } else if parts.is_empty() {
            format!("No cost recorded in {}", sessions(c.sessions))
        } else {
            format!("{} in {}", parts.join(", "), sessions(c.sessions))
        };
        if c.unpriced > 0 {
            let steps = if c.unpriced == 1 { "step" } else { "steps" };
            line.push_str(&format!(" · {} {steps} without a price", c.unpriced));
        }
        out.push(line);
        for (target, r) in &c.session_links {
            if let Resolved::Missing(why) = r {
                out.push(format!("{target} · {why}"));
            }
        }
    }
    for (target, r) in &c.run_links {
        out.push(match r {
            Resolved::Resolved(r) => {
                let when = r
                    .finished
                    .get(..16)
                    .unwrap_or(&r.finished)
                    .replace('T', " ");
                format!(
                    "{} · {when} · {} passed, {} failed, {} ignored",
                    r.configuration, r.passed, r.failed, r.ignored
                )
            }
            Resolved::Missing(why) => format!("{target} · {why}"),
        });
    }
    out
}
