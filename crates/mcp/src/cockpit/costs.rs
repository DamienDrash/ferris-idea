//! Costs and the budget on the `agents` tile of the project cockpit (`SPEC-0351` v5 behaviours
//! 29–31): the `cost` events of the session history summed per currency, never across
//! currencies, and a budget per project with its share spent. A budget only informs.

use std::collections::BTreeMap;
use std::path::Path;

use ferris_idea_core::cockpit_settings::Budget;
use ferris_idea_core::session_history::{self, Event, SessionSummary};
use serde_json::{Value, json};

use super::{Inputs, round2};

/// One `cost` event.
struct Cost {
    /// Seconds since the Unix epoch.
    at: u64,
    currency: Option<String>,
    micros: Option<u64>,
    estimate: bool,
    billed: Option<bool>,
    input: u64,
    output: u64,
}

/// The cost events of `sessions`.
fn costs_of(i: &Inputs<'_>, dir: &Path, sessions: &[SessionSummary]) -> Vec<Cost> {
    let kinds = ["cost".to_owned()];
    let mut out = Vec::new();
    for s in sessions {
        let mut from = 0;
        loop {
            let Ok(page) = session_history::read_session(dir, i.root, &s.id, from, 1_000, &kinds)
            else {
                break;
            };
            for l in &page.lines {
                if let Event::Cost {
                    input_tokens,
                    output_tokens,
                    cost_micros,
                    currency,
                    estimate,
                    billed,
                    ..
                } = &l.line.event
                {
                    out.push(Cost {
                        at: l.line.time / 1000,
                        currency: currency.clone(),
                        micros: *cost_micros,
                        estimate: *estimate,
                        billed: *billed,
                        input: *input_tokens,
                        output: *output_tokens,
                    });
                }
            }
            match page.next {
                Some(n) if n > from => from = n,
                _ => break,
            }
        }
    }
    out
}

/// A priced cost: its currency and micro-units; `None` without a price or a currency.
fn priced(c: &Cost) -> Option<(&str, u64)> {
    Some((c.currency.as_deref()?, c.micros?))
}

/// The `cost` values of behaviour 29 for `costs`.
fn cost_values(costs: &[Cost]) -> (Value, u64) {
    let mut by: BTreeMap<&str, [u64; 3]> = BTreeMap::new();
    let mut unpriced = 0;
    for c in costs {
        match priced(c) {
            Some((cur, m)) => {
                let part = if c.billed == Some(false) {
                    2
                } else if c.estimate {
                    1
                } else {
                    0
                };
                by.entry(cur).or_default()[part] += m;
            }
            None => unpriced += 1,
        }
    }
    let cost: BTreeMap<&str, Value> = by
        .into_iter()
        .map(|(cur, [p, e, n])| (cur, json!({"priced": p, "estimated": e, "not_billed": n})))
        .collect();
    (json!(cost), unpriced)
}

/// Adds `cost`, `input_tokens`, `output_tokens`, `unpriced_steps` and `cost_note` to the values
/// of the `agents` tile for the sessions of the period (behaviour 29).
pub fn add_costs(i: &Inputs<'_>, dir: &Path, sessions: &[SessionSummary], values: &mut Value) {
    let costs = costs_of(i, dir, sessions);
    let (cost, unpriced) = cost_values(&costs);
    let none = cost.as_object().is_none_or(serde_json::Map::is_empty);
    let note = if costs.is_empty() {
        Some("No cost recorded".to_owned())
    } else if none {
        Some(format!("{unpriced} steps without a price"))
    } else {
        None
    };
    if let Some(v) = values.as_object_mut() {
        v.insert("cost".into(), cost);
        v.insert(
            "input_tokens".into(),
            json!(costs.iter().map(|c| c.input).sum::<u64>()),
        );
        v.insert(
            "output_tokens".into(),
            json!(costs.iter().map(|c| c.output).sum::<u64>()),
        );
        v.insert("unpriced_steps".into(), json!(unpriced));
        if let Some(n) = note {
            v.insert("cost_note".into(), json!(n));
        }
        let currencies = v
            .get("cost")
            .and_then(Value::as_object)
            .map_or(0, serde_json::Map::len);
        if currencies > 1 {
            v.insert(
                "cost_series_note".into(),
                json!(format!("costs in {currencies} currencies")),
            );
        }
    }
}

/// The weekly `cost` points (priced plus estimated, micro-units) when the period has exactly one
/// currency; otherwise `Err` with the reason (behaviour 29).
pub fn weekly(
    i: &Inputs<'_>,
    dir: &Path,
    sessions: &[SessionSummary],
    weeks: &[(u64, u64)],
) -> Result<Vec<Option<u64>>, String> {
    let costs = costs_of(i, dir, sessions);
    let currencies: std::collections::BTreeSet<&str> = costs
        .iter()
        .filter_map(|c| priced(c).map(|p| p.0))
        .collect();
    if currencies.len() != 1 {
        return Err(format!("costs in {} currencies", currencies.len()));
    }
    Ok(weeks
        .iter()
        .map(|&(ws, we)| {
            let week: Vec<u64> = costs
                .iter()
                .filter(|c| c.at > ws && c.at <= we && c.billed != Some(false))
                .filter_map(|c| priced(c).map(|p| p.1))
                .collect();
            (!week.is_empty()).then(|| week.iter().sum())
        })
        .collect())
}

/// Adds `budget` and `budget_share` to the values of the `agents` tile (behaviour 30).
pub fn add_budget(i: &Inputs<'_>, dir: Option<&Path>, budget: &Budget, values: &mut Value) {
    let start = budget.period.start(i.as_of);
    let costs = dir.map_or_else(Vec::new, |dir| {
        let sessions: Vec<SessionSummary> = session_history::list_sessions(dir, i.root, 0, 100_000)
            .sessions
            .into_iter()
            .filter(|s| s.ended / 1000 >= start && s.started / 1000 <= i.as_of)
            .collect();
        costs_of(i, dir, &sessions)
    });
    let in_period: Vec<&Cost> = costs
        .iter()
        .filter(|c| c.at >= start && c.at <= i.as_of && c.billed != Some(false))
        .collect();
    let mine: Vec<&&Cost> = in_period
        .iter()
        .filter(|c| c.currency.as_deref() == Some(budget.currency.as_str()) && c.micros.is_some())
        .collect();
    let spent: u64 = mine.iter().filter_map(|c| c.micros).sum();
    let others: std::collections::BTreeSet<&str> = in_period
        .iter()
        .filter_map(|c| priced(c).map(|p| p.0))
        .filter(|c| *c != budget.currency)
        .collect();
    let share = round2(spent as f64 * 100.0 / budget.micros().max(1) as f64);
    if let Some(v) = values.as_object_mut() {
        v.insert(
            "budget".into(),
            json!({
                "amount": budget.amount,
                "currency": budget.currency,
                "period": budget.period.name(),
                "start": start,
                "spent": round2(spent as f64 / 1_000_000.0),
                "share": share,
                "includes_estimates": mine.iter().any(|c| c.estimate),
                "other_currencies": others.len(),
            }),
        );
        v.insert("budget_share".into(), json!(share));
    }
}

/// The sentence of the budget's hint (behaviour 31): "Budget spent: 104.20 of 100.00 EUR this
/// month".
pub fn budget_sentence(budget: &Value) -> Option<String> {
    let spent = budget.get("spent")?.as_f64()?;
    let amount = budget.get("amount")?.as_f64()?;
    let currency = budget.get("currency")?.as_str()?;
    let period = budget.get("period")?.as_str()?;
    Some(format!(
        "Budget spent: {spent:.2} of {amount:.2} {currency} this {period}"
    ))
}
