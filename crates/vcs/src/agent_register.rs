//! The agent register of `SPEC-0374`: per agent and model, what the session history (`SPEC-0344`)
//! and the change sets (`SPEC-0340`) of a workspace measured over a period — runtimes, success and
//! costs. Every figure names its source; where nothing was recorded it is `null` with the reason,
//! never an estimate. Only kinds, times, counts, models and costs are read (behaviour 9).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ferris_idea_core::session_history::{self, Event};
use serde_json::{Map, Value, json};

use crate::change_set::{ChangeSet, SETS_DIR, Store};

/// The most sessions and change sets of a period read (behaviour 8).
pub const MAX_RECORDS: usize = 2000;
/// The longest agent name kept (behaviour 2).
const MAX_NAME: usize = 80;
const HISTORY: &str = "session history";
const SETS: &str = "change sets";

/// What a set came to at a time (`SPEC-0351` v8 behaviour 43).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// A file of it is applied and none undone.
    Kept,
    /// Only rejected files.
    Rejected,
    /// A file of it was rolled back.
    Undone,
    /// Nothing decided yet.
    Open,
}

/// The state a file reaches by an event's action, `None` when the action decides nothing.
fn file_state(action: &str) -> Option<Outcome> {
    match action.split(' ').next().unwrap_or_default() {
        "apply" | "collect" => Some(Outcome::Kept),
        "reject" => Some(Outcome::Rejected),
        "undo" => Some(Outcome::Undone),
        _ => None,
    }
}

/// The outcome of `set` from its events at or before `until_ms`, and the time of the last of
/// them in ms (`None` without an event by then).
pub fn outcome(set: &ChangeSet, until_ms: u64) -> (Outcome, Option<u64>) {
    let mut files: BTreeMap<&str, Outcome> = BTreeMap::new();
    let mut last = None;
    for e in set.events.iter().filter(|e| e.time <= until_ms) {
        last = Some(last.map_or(e.time, |l: u64| l.max(e.time)));
        if let Some(state) = file_state(&e.action) {
            for f in &e.files {
                files.insert(f, state);
            }
        }
    }
    let has = |o| files.values().any(|s| *s == o);
    let o = if has(Outcome::Undone) {
        Outcome::Undone
    } else if has(Outcome::Kept) {
        Outcome::Kept
    } else if has(Outcome::Rejected) {
        Outcome::Rejected
    } else {
        Outcome::Open
    };
    (o, last)
}

/// What the register is asked.
#[derive(Debug, Clone)]
pub struct Query {
    /// The workspace's root.
    pub root: PathBuf,
    /// The session history folder beside the grant file; `None` without a settings folder.
    pub history: Option<PathBuf>,
    /// The end of the period, seconds since the epoch.
    pub as_of: u64,
    /// The period's length in days, 1 to 365.
    pub days: u32,
    /// Only this agent's row.
    pub agent: Option<String>,
}

/// Success counts (behaviour 4).
#[derive(Debug, Default, Clone)]
struct Success {
    kept: u64,
    rejected: u64,
    undone: u64,
    open: u64,
}

impl Success {
    fn add(&mut self, o: Outcome) {
        match o {
            Outcome::Kept => self.kept += 1,
            Outcome::Rejected => self.rejected += 1,
            Outcome::Undone => self.undone += 1,
            Outcome::Open => self.open += 1,
        }
    }

    fn value(&self) -> Value {
        let decided = self.kept + self.rejected + self.undone;
        let rate =
            (decided > 0).then(|| (self.kept as f64 * 10_000.0 / decided as f64).round() / 100.0);
        let mut v = json!({
            "kept": self.kept, "rejected": self.rejected, "undone": self.undone,
            "open": self.open, "rate": rate, "source": SETS,
        });
        if rate.is_none() {
            v["reason"] = json!("no change set was decided in the period");
        }
        v
    }
}

/// Costs of one agent or model (behaviour 5).
#[derive(Debug, Default, Clone)]
struct Costs {
    input: u64,
    output: u64,
    /// Per currency: priced, estimated, not billed (micro-units).
    by: BTreeMap<String, [u64; 3]>,
    unpriced: u64,
    events: u64,
}

impl Costs {
    fn add(&mut self, e: &Event) {
        let Event::Cost {
            input_tokens,
            output_tokens,
            cost_micros,
            currency,
            estimate,
            billed,
            ..
        } = e
        else {
            return;
        };
        self.events += 1;
        self.input += input_tokens;
        self.output += output_tokens;
        match (currency, cost_micros) {
            (Some(cur), Some(m)) => {
                let part = if *billed == Some(false) {
                    2
                } else if *estimate {
                    1
                } else {
                    0
                };
                self.by.entry(cur.clone()).or_default()[part] += m;
            }
            _ => self.unpriced += 1,
        }
    }

    fn value(&self, cost_unknown: u64) -> Value {
        if self.events == 0 {
            return json!({"value": null, "reason": "no cost recorded", "source": HISTORY,
                "cost_unknown_turns": cost_unknown});
        }
        let by: BTreeMap<&str, Value> = self
            .by
            .iter()
            .map(|(c, [p, e, n])| {
                (
                    c.as_str(),
                    json!({"priced_micros": p, "estimated_micros": e, "not_billed_micros": n}),
                )
            })
            .collect();
        json!({
            "input_tokens": self.input, "output_tokens": self.output, "by_currency": by,
            "unpriced_steps": self.unpriced, "cost_unknown_turns": cost_unknown, "source": HISTORY,
        })
    }
}

/// Everything measured of one agent.
#[derive(Debug, Default)]
struct Row {
    sessions: u64,
    turns_ms: Vec<u64>,
    turn_errors: u64,
    cost_unknown: u64,
    tool_calls: u64,
    call_errors: u64,
    refused: u64,
    call_ms: u64,
    costs: Costs,
    success: Success,
    models: BTreeMap<String, (Costs, Success)>,
    in_history: bool,
}

/// The nearest-rank `p` percentile of sorted `xs` (behaviour 3).
fn percentile(xs: &[u64], p: f64) -> Option<u64> {
    if xs.is_empty() {
        return None;
    }
    let rank = ((p * xs.len() as f64).ceil() as usize).clamp(1, xs.len());
    Some(xs[rank - 1])
}

fn cut(name: &str) -> String {
    let name = name.trim();
    let name = if name.is_empty() { "unknown" } else { name };
    name.chars().take(MAX_NAME).collect()
}

/// The agent a session's client names (behaviour 2).
pub fn session_agent(client: &str) -> String {
    if let Some(id) = client.strip_prefix("hosted agent ") {
        let id = id.trim();
        let base = match id.rsplit_once('-') {
            Some((b, n))
                if !b.is_empty() && !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) =>
            {
                b
            }
            _ => id,
        };
        return cut(base);
    }
    let name = match client.trim().rsplit_once(' ') {
        Some((n, v)) if v.starts_with(|c: char| c.is_ascii_digit() || c == 'v') => n,
        _ => client,
    };
    cut(name)
}

/// The agent a change set names (behaviour 2).
pub fn set_agent(agent: &str) -> String {
    cut(agent.split_whitespace().next().unwrap_or_default())
}

/// The register of `q` (behaviours 1–8).
pub fn register(q: &Query) -> Value {
    let days = q.days.clamp(1, 365);
    let from = q.as_of.saturating_sub(u64::from(days) * 86_400);
    let in_period = |ms: u64| (from..=q.as_of).contains(&(ms / 1000));
    let mut rows: BTreeMap<String, Row> = BTreeMap::new();
    let mut sources = Vec::new();

    // Session history (behaviours 3, 5).
    match &q.history {
        None => sources.push(
            json!({"kind": HISTORY, "path": null, "newest": null, "reason": "no settings folder"}),
        ),
        Some(dir) => {
            let folder = session_history::workspace_dir(dir, &q.root);
            let list = session_history::list_sessions(dir, &q.root, 0, MAX_RECORDS);
            let mut newest: Option<u64> = None;
            let mut counted = 0usize;
            for s in list.sessions.iter().filter(|s| in_period(s.ended)) {
                counted += 1;
                newest = Some(newest.map_or(s.ended, |n| n.max(s.ended)));
                let row = rows.entry(session_agent(&s.client)).or_default();
                row.in_history = true;
                row.sessions += 1;
                row.tool_calls += s.tool_calls;
                row.call_errors += s.errors;
                row.refused += s.refused;
                row.call_ms += s.duration_ms;
                read_lines(dir, &q.root, &s.id, row);
            }
            let mut src = json!({
                "kind": HISTORY,
                "path": folder.display().to_string(),
                "newest": newest.map(|t| t / 1000),
            });
            if counted == 0 {
                src["reason"] = json!("not recorded");
            }
            let more = list.total.saturating_sub(list.sessions.len());
            if more > 0 {
                src["truncated"] = json!(more);
            }
            sources.push(src);
        }
    }

    // Change sets (behaviour 4).
    let until_ms = q.as_of.saturating_mul(1000);
    let mut sets = Store::of(&q.root).list();
    sets.sort_by_key(|s| std::cmp::Reverse(s.created));
    let truncated = sets.len().saturating_sub(MAX_RECORDS);
    let mut newest: Option<u64> = None;
    for set in sets.iter().take(MAX_RECORDS) {
        let (o, last) = outcome(set, until_ms);
        let Some(last) = last.filter(|t| in_period(*t)) else {
            continue;
        };
        newest = Some(newest.map_or(last, |n| n.max(last)));
        let row = rows.entry(set_agent(&set.meta.agent)).or_default();
        row.success.add(o);
        let model = cut(set.meta.model.as_deref().unwrap_or("unknown"));
        row.models.entry(model).or_default().1.add(o);
    }
    let mut src = json!({
        "kind": SETS,
        "path": q.root.join(SETS_DIR).display().to_string(),
        "newest": newest.map(|t| t / 1000),
    });
    if newest.is_none() {
        src["reason"] = json!("not recorded");
    }
    if truncated > 0 {
        src["truncated"] = json!(truncated);
    }
    sources.push(src);

    let agents: Vec<Value> = rows
        .into_iter()
        .filter(|(name, _)| q.agent.as_ref().is_none_or(|a| a == name))
        .map(|(name, row)| row_value(name, row))
        .collect();
    json!({
        "period": {"from": from, "to": q.as_of, "days": days},
        "sources": sources,
        "agents": agents,
    })
}

/// Reads the `turn` and `cost` lines of session `id` into `row`.
fn read_lines(dir: &Path, root: &Path, id: &str, row: &mut Row) {
    let kinds = ["turn".to_owned(), "cost".to_owned()];
    let mut from = 0;
    loop {
        let Ok(page) = session_history::read_session(dir, root, id, from, 1_000, &kinds) else {
            return;
        };
        for l in &page.lines {
            match &l.line.event {
                Event::Turn {
                    duration_ms,
                    stop_reason,
                    cost_unknown,
                    ..
                } => {
                    row.turns_ms.push(*duration_ms);
                    row.turn_errors += u64::from(stop_reason == "error");
                    row.cost_unknown += u64::from(*cost_unknown);
                }
                e @ Event::Cost { model, .. } => {
                    row.costs.add(e);
                    row.models.entry(cut(model)).or_default().0.add(e);
                }
                _ => {}
            }
        }
        match page.next {
            Some(n) if n > from => from = n,
            _ => return,
        }
    }
}

fn row_value(name: String, mut row: Row) -> Value {
    row.turns_ms.sort_unstable();
    let runtime = if row.in_history {
        let mut r = json!({
            "sessions": row.sessions, "tool_calls": row.tool_calls,
            "call_errors": row.call_errors, "refused": row.refused, "call_ms": row.call_ms,
            "turns": row.turns_ms.len(), "source": HISTORY,
        });
        if row.turns_ms.is_empty() {
            r["median_turn_ms"] = Value::Null;
            r["p90_turn_ms"] = Value::Null;
            r["turn_errors"] = Value::Null;
            r["turn_reason"] = json!("no turn recorded");
        } else {
            r["median_turn_ms"] = json!(percentile(&row.turns_ms, 0.5));
            r["p90_turn_ms"] = json!(percentile(&row.turns_ms, 0.9));
            r["turn_errors"] = json!(row.turn_errors);
        }
        r
    } else {
        json!({"value": null, "reason": "no session recorded in the period", "source": HISTORY})
    };
    let models: Map<String, Value> = row
        .models
        .iter()
        .map(|(m, (c, s))| (m.clone(), json!({"cost": c.value(0), "success": s.value()})))
        .collect();
    json!({
        "agent": name,
        "runtime": runtime,
        "success": row.success.value(),
        "cost": row.costs.value(row.cost_unknown),
        "models": models,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_percentiles_and_success() {
        assert_eq!(session_agent("hosted agent claude-3"), "claude");
        assert_eq!(session_agent("hosted agent fake"), "fake");
        assert_eq!(session_agent("claude-code 1.2.3"), "claude-code");
        assert_eq!(session_agent("my tool"), "my tool");
        assert_eq!(set_agent("codex via mcp"), "codex");
        assert_eq!(set_agent(""), "unknown");
        assert_eq!(session_agent(&"x".repeat(200)).len(), MAX_NAME);
        let xs = [100, 300, 500];
        assert_eq!(percentile(&xs, 0.5), Some(300));
        assert_eq!(percentile(&xs, 0.9), Some(500));
        assert_eq!(percentile(&[], 0.5), None);
        let mut s = Success::default();
        s.add(Outcome::Open);
        assert_eq!(s.value()["rate"], Value::Null);
        s.add(Outcome::Kept);
        s.add(Outcome::Kept);
        s.add(Outcome::Rejected);
        assert_eq!(s.value()["rate"], json!(66.67));
    }
}
