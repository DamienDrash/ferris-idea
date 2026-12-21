//! The agents' success rate of `SPEC-0351` v8 (behaviours 43–45): every change set of the
//! workspace (`SPEC-0340`) replayed up to `as_of` — kept, rejected, undone or still open — per
//! agent over the cockpit's period. Only recorded outcomes count; without one the rate is `null`
//! with the reason, never an estimate.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value, json};

use ferris_idea_vcs::change_set::{SETS_DIR, Store};

use super::{Inputs, Source, round2};

/// What a set came to and how it is found, shared with the agent register (`SPEC-0374`).
pub use ferris_idea_vcs::agent_register::{Outcome, outcome};

/// The counts of one agent or of all (behaviour 44).
#[derive(Debug, Default, Clone, Serialize)]
struct Counts {
    kept: u64,
    rejected: u64,
    undone: u64,
    open: u64,
    rate: Option<f64>,
}

impl Counts {
    fn add(&mut self, o: Outcome) {
        match o {
            Outcome::Kept => self.kept += 1,
            Outcome::Rejected => self.rejected += 1,
            Outcome::Undone => self.undone += 1,
            Outcome::Open => self.open += 1,
        }
    }

    fn rated(mut self) -> Self {
        let decided = self.kept + self.rejected + self.undone;
        self.rate = (decided > 0).then(|| round2(self.kept as f64 * 100.0 / decided as f64));
        self
    }
}

/// Adds `success` and `success_rate` to the values of the `agents` tile and the change-set
/// folder to its sources (behaviour 44).
pub fn add_success(i: &Inputs<'_>, values: &mut Map<String, Value>, sources: &mut Vec<Source>) {
    let until_ms = i.as_of.saturating_mul(1000);
    let mut all = Counts::default();
    let mut by: BTreeMap<String, Counts> = BTreeMap::new();
    let mut newest: Option<u64> = None;
    for set in Store::of(i.root).list() {
        let (o, last) = outcome(&set, until_ms);
        let Some(last) = last.filter(|t| i.in_period(t / 1000)) else {
            continue;
        };
        newest = Some(newest.map_or(last, |n| n.max(last)));
        let agent = set
            .meta
            .agent
            .split_whitespace()
            .next()
            .unwrap_or("unknown")
            .to_owned();
        all.add(o);
        by.entry(agent).or_default().add(o);
    }
    let all = all.rated();
    let mut success = serde_json::to_value(&all).unwrap_or(Value::Null);
    success["by_agent"] = json!(
        by.into_iter()
            .map(|(k, c)| (k, c.rated()))
            .collect::<BTreeMap<_, _>>()
    );
    if all.rate.is_none() {
        success["reason"] = json!("no change set was decided in the period");
    }
    values.insert("success_rate".into(), json!(all.rate));
    values.insert("success".into(), success);
    sources.push(Source {
        kind: "change sets",
        path: i.root.join(SETS_DIR).display().to_string(),
        time: newest.map(|t| t / 1000),
    });
}
