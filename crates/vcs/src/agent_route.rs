//! Routing suggestions (`SPEC-0375` v1, ROADMAP M15.2): the agents of the agent register
//! (`SPEC-0374`) ranked by one measure, each place with the figures behind it and their sources.
//! It ranks and explains only; a person or the granted policy decides, and nothing is started.

use std::cmp::Ordering;

use serde_json::{Value, json};

/// What comes first (behaviour 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prefer {
    /// The success rate, highest first.
    Success,
    /// The median turn, shortest first.
    Speed,
    /// The cost per kept change set in one currency, lowest first.
    Cost,
}

impl Prefer {
    /// The measure named `s`.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "success" => Some(Self::Success),
            "speed" => Some(Self::Speed),
            "cost" => Some(Self::Cost),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Speed => "speed",
            Self::Cost => "cost",
        }
    }
}

/// Default and bounds of `min_decided` (behaviour 4).
pub const MIN_DECIDED: (u64, u64, u64) = (1, 1000, 5);

/// What a ranking asks for.
#[derive(Debug, Clone)]
pub struct Ask {
    /// What comes first.
    pub prefer: Prefer,
    /// Needed for [`Prefer::Cost`] only.
    pub currency: Option<String>,
    /// Decided change sets an agent needs to be ranked.
    pub min_decided: u64,
}

/// One agent's figures taken from its register row.
struct Figures {
    agent: String,
    kept: u64,
    decided: u64,
    rate: Option<f64>,
    median: Option<u64>,
    /// Cost per kept set in the asked currency, micro-units.
    per_kept: Option<u64>,
}

fn figures(row: &Value, currency: Option<&str>) -> Figures {
    let s = &row["success"];
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    let kept = n(&s["kept"]);
    let decided = kept + n(&s["rejected"]) + n(&s["undone"]);
    let spent = currency.and_then(|c| {
        let by = &row["cost"]["by_currency"][c];
        (!by.is_null()).then(|| n(&by["priced_micros"]) + n(&by["estimated_micros"]))
    });
    Figures {
        agent: row["agent"].as_str().unwrap_or_default().to_owned(),
        kept,
        decided,
        rate: s["rate"].as_f64(),
        median: row["runtime"]["median_turn_ms"].as_u64(),
        per_kept: spent.filter(|_| kept > 0).map(|m| m / kept),
    }
}

/// Why `f` cannot be ranked by `ask`, or `None` (behaviours 4, 5).
fn unranked(f: &Figures, ask: &Ask) -> Option<String> {
    if f.decided < ask.min_decided {
        return Some(format!(
            "only {} decided change sets, fewer than {}",
            f.decided, ask.min_decided
        ));
    }
    match ask.prefer {
        Prefer::Success => None,
        Prefer::Speed => f.median.is_none().then(|| "no turn recorded".to_owned()),
        Prefer::Cost if f.kept == 0 => Some("no change set kept".to_owned()),
        Prefer::Cost => f.per_kept.is_none().then(|| {
            format!(
                "no cost recorded in {}",
                ask.currency.as_deref().unwrap_or_default()
            )
        }),
    }
}

/// The order of behaviours 2 and 3.
fn order(a: &Figures, b: &Figures, prefer: Prefer) -> Ordering {
    let rate = |f: &Figures| f.rate.unwrap_or(-1.0);
    let by_rate = rate(b).total_cmp(&rate(a));
    let by_median = match (a.median, b.median) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    let first = match prefer {
        Prefer::Success => Ordering::Equal,
        Prefer::Speed => by_median,
        Prefer::Cost => a.per_kept.cmp(&b.per_kept),
    };
    first
        .then(by_rate)
        .then(by_median)
        .then_with(|| a.agent.cmp(&b.agent))
}

fn money(micros: u64, currency: &str) -> String {
    format!("{currency} {:.2}", micros as f64 / 1_000_000.0)
}

/// The sentence of behaviour 6.
fn why(f: &Figures, ask: &Ask) -> String {
    let mut parts = vec![format!(
        "kept {} of {} decided change sets ({:.2} %, change sets)",
        f.kept,
        f.decided,
        f.rate.unwrap_or(0.0)
    )];
    parts.push(match f.median {
        Some(ms) => format!("median turn {ms} ms (session history)"),
        None => "no turn recorded (session history)".to_owned(),
    });
    if let (Prefer::Cost, Some(m), Some(c)) = (ask.prefer, f.per_kept, ask.currency.as_deref()) {
        parts.push(format!("{} per kept set (session history)", money(m, c)));
    }
    parts.join("; ")
}

/// The measure's value of `f` as text, for the comparison of behaviour 7.
fn measure(f: &Figures, ask: &Ask) -> String {
    match ask.prefer {
        Prefer::Success => format!("{:.2} % kept", f.rate.unwrap_or(0.0)),
        Prefer::Speed => format!("a median turn of {} ms", f.median.unwrap_or(0)),
        Prefer::Cost => format!(
            "{} per kept set",
            money(
                f.per_kept.unwrap_or(0),
                ask.currency.as_deref().unwrap_or_default()
            )
        ),
    }
}

/// The routing suggestion of `register` (an answer of
/// [`crate::agent_register::register`]) for `ask` (behaviours 1–8).
pub fn route(register: &Value, ask: &Ask) -> Value {
    let rows = register["agents"].as_array().cloned().unwrap_or_default();
    let mut ranked = Vec::new();
    let mut not_ranked = Vec::new();
    for row in &rows {
        let f = figures(row, ask.currency.as_deref());
        match unranked(&f, ask) {
            Some(reason) => not_ranked.push(json!({"agent": f.agent, "reason": reason})),
            None => ranked.push(f),
        }
    }
    ranked.sort_by(|a, b| order(a, b, ask.prefer));
    let suggestion = match ranked.as_slice() {
        [] => json!({"agent": null, "reason": "no agent has enough records"}),
        [one] => json!({"agent": one.agent, "reason": format!(
            "{}; no other agent has enough records to compare", measure(one, ask))}),
        [one, two, ..] => json!({"agent": one.agent, "reason": format!(
            "{} against {} of {}", measure(one, ask), measure(two, ask), two.agent)}),
    };
    let ranked: Vec<Value> = ranked
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let mut v = json!({
                "place": i + 1,
                "agent": f.agent,
                "success": {"rate": f.rate, "kept": f.kept, "decided": f.decided,
                    "source": "change sets"},
                "median_turn_ms": f.median,
                "why": why(f, ask),
            });
            if ask.prefer == Prefer::Cost {
                v["cost_per_kept_micros"] = json!(f.per_kept);
            }
            v
        })
        .collect();
    json!({
        "period": register["period"],
        "prefer": ask.prefer.name(),
        "min_decided": ask.min_decided,
        "currency": ask.currency,
        "suggestion": suggestion,
        "decides": "a person or the granted policy; this suggestion started and assigned nothing",
        "ranked": ranked,
        "not_ranked": not_ranked,
        "sources": register["sources"],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(agent: &str, kept: u64, decided: u64, median: Option<u64>, cost: Value) -> Value {
        let rate = (decided > 0).then(|| (kept as f64 * 10_000.0 / decided as f64).round() / 100.0);
        json!({
            "agent": agent,
            "success": {"kept": kept, "rejected": decided - kept, "undone": 0, "open": 1,
                "rate": rate},
            "runtime": {"median_turn_ms": median},
            "cost": {"by_currency": cost},
        })
    }

    fn register(rows: Vec<Value>) -> Value {
        json!({"period": {"from": 1, "to": 2, "days": 30}, "sources": [], "agents": rows})
    }

    fn ask(prefer: Prefer, currency: Option<&str>) -> Ask {
        Ask {
            prefer,
            currency: currency.map(str::to_owned),
            min_decided: MIN_DECIDED.2,
        }
    }

    fn names(answer: &Value, key: &str) -> Vec<String> {
        answer[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["agent"].as_str().unwrap().to_owned())
            .collect()
    }

    /// SPEC-0375 AK-1.
    #[test]
    fn success_and_speed_rank_only_agents_with_enough_records() {
        let reg = register(vec![
            row("claude", 4, 5, Some(2400), json!({})),
            row("codex", 3, 5, Some(900), json!({})),
            row("lucky", 1, 1, Some(10), json!({})),
            row("quiet", 6, 6, None, json!({})),
        ]);
        let a = route(&reg, &ask(Prefer::Success, None));
        assert_eq!(names(&a, "ranked"), ["quiet", "claude", "codex"], "{a}");
        assert_eq!(a["ranked"][1]["place"], 2);
        assert_eq!(
            a["ranked"][1]["why"],
            "kept 4 of 5 decided change sets (80.00 %, change sets); \
             median turn 2400 ms (session history)"
        );
        assert_eq!(
            a["not_ranked"],
            json!([{"agent": "lucky", "reason": "only 1 decided change sets, fewer than 5"}])
        );
        assert_eq!(a["suggestion"]["agent"], "quiet");
        assert_eq!(
            a["suggestion"]["reason"],
            "100.00 % kept against 80.00 % kept of claude"
        );
        assert!(
            a["decides"]
                .as_str()
                .unwrap()
                .contains("started and assigned nothing")
        );
        assert_eq!(a, route(&reg, &ask(Prefer::Success, None)), "reproducible");

        let s = route(&reg, &ask(Prefer::Speed, None));
        assert_eq!(names(&s, "ranked"), ["codex", "claude"], "{s}");
        assert_eq!(names(&s, "not_ranked"), ["lucky", "quiet"]);
        assert_eq!(s["not_ranked"][1]["reason"], "no turn recorded");
        assert_eq!(
            s["suggestion"]["reason"],
            "a median turn of 900 ms against a median turn of 2400 ms of claude"
        );

        let none = route(&register(vec![]), &ask(Prefer::Success, None));
        assert_eq!(none["suggestion"]["agent"], Value::Null);
        assert_eq!(none["suggestion"]["reason"], "no agent has enough records");
    }

    /// SPEC-0375 AK-2.
    #[test]
    fn cost_ranks_per_kept_set_in_one_currency_only() {
        let usd = |p: u64, e: u64| json!({"USD": {"priced_micros": p, "estimated_micros": e, "not_billed_micros": 9}});
        let reg = register(vec![
            // 4 kept, 2.00 + 0.40 USD: 0.60 per kept set.
            row("claude", 4, 5, Some(2400), usd(2_000_000, 400_000)),
            // 5 kept, 1.50 USD: 0.30 per kept set.
            row("codex", 5, 5, Some(900), usd(1_500_000, 0)),
            row(
                "euro",
                5,
                5,
                Some(800),
                json!({"EUR": {"priced_micros": 1}}),
            ),
            row("idle", 0, 5, Some(800), usd(1, 0)),
        ]);
        let a = route(&reg, &ask(Prefer::Cost, Some("USD")));
        assert_eq!(names(&a, "ranked"), ["codex", "claude"], "{a}");
        assert_eq!(a["ranked"][0]["cost_per_kept_micros"], 300_000);
        assert_eq!(a["ranked"][1]["cost_per_kept_micros"], 600_000);
        assert!(
            a["ranked"][1]["why"]
                .as_str()
                .unwrap()
                .ends_with("USD 0.60 per kept set (session history)")
        );
        assert_eq!(
            a["not_ranked"],
            json!([
                {"agent": "euro", "reason": "no cost recorded in USD"},
                {"agent": "idle", "reason": "no change set kept"},
            ])
        );
        assert_eq!(
            a["suggestion"]["reason"],
            "USD 0.30 per kept set against USD 0.60 per kept set of claude"
        );
        assert_eq!(a["currency"], "USD");
    }
}
