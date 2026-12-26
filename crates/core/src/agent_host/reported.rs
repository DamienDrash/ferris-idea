//! What an agent reports of its turns' use and of its plan's limits (`SPEC-0368` v2.12 behaviour
//! 29): only figures that were sent; one that is missing stays missing and never becomes a 0.

use serde::Serialize;
use serde_json::Value;

/// The ACP extension notification the Claude Agent's adapter sends when a turn ends.
pub const USAGE_NOTICE: &str = "_ferris-idea/usage";
/// The most models and windows kept, and the longest name in characters.
const MOST: usize = 8;
const NAME_CHARS: usize = 60;

/// One model's use in a turn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ModelUse {
    /// The model as the agent names it.
    pub model: String,
    /// Input tokens, with the cache's.
    pub input_tokens: Option<u64>,
    /// Those of them read from the cache.
    pub cached_tokens: Option<u64>,
    /// Output tokens.
    pub output_tokens: Option<u64>,
    /// The estimate at API prices, in millionths of a US dollar.
    pub cost_micros: Option<u64>,
    /// Whether the use is billed per token (`false` under a plan).
    pub billed: Option<bool>,
}

/// One window of the plan's limits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LimitWindow {
    /// The window as the agent names it (`seven_day`).
    pub window: String,
    /// Its state as the agent names it (`allowed_warning`).
    pub status: String,
    /// How much of it is used.
    pub used_percent: Option<u32>,
    /// When it resets, Unix seconds.
    pub resets_at: Option<u64>,
}

/// The last ended turn's use and the latest limits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Reported {
    /// The last turn that ended; 0 before the first.
    pub turn: u64,
    /// Its use per model; empty when the agent reported none.
    pub models: Vec<ModelUse>,
    /// The latest limits reported; empty when none ever came.
    pub limits: Vec<LimitWindow>,
    /// The agent says that extra usage is in use.
    pub extra_usage: bool,
    /// The turn whose end brought the limits, and when (Unix seconds).
    pub limits_turn: u64,
    /// See `limits_turn`.
    pub limits_at: u64,
    /// The running turn's use, until it ends; not shown and not answered.
    #[serde(skip)]
    pub pending: Vec<ModelUse>,
}

fn name(v: &Value) -> String {
    let name = super::without_escapes(v.as_str().unwrap_or(""));
    name.trim().chars().take(NAME_CHARS).collect()
}

fn list<T>(v: &Value, one: impl Fn(&Value) -> T) -> Vec<T> {
    let objects = v.as_array().into_iter().flatten().filter(|e| e.is_object());
    objects.take(MOST).map(one).collect()
}

impl Reported {
    /// Takes the notification's `params` during turn `turn` (the number it ends with).
    pub(super) fn notice(&mut self, params: &Value, turn: u64, now: u64) {
        self.pending = list(&params["models"], |m| ModelUse {
            model: name(&m["model"]),
            input_tokens: m["input_tokens"].as_u64(),
            cached_tokens: m["cached_tokens"].as_u64(),
            output_tokens: m["output_tokens"].as_u64(),
            cost_micros: m["cost_micros"].as_u64(),
            billed: m["billed"].as_bool(),
        });
        let limits = list(&params["limits"], |l| LimitWindow {
            window: name(&l["window"]),
            status: name(&l["status"]),
            used_percent: l["used_percent"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok()),
            resets_at: l["resets_at"].as_u64(),
        });
        if !limits.is_empty() {
            self.limits = limits;
            self.extra_usage = params["extra_usage"].as_bool().unwrap_or(false);
            (self.limits_turn, self.limits_at) = (turn, now);
        }
    }

    /// Turn `turn` ended: what its notice said is its use, nothing when none came.
    pub(super) fn turn_ended(&mut self, turn: u64) {
        self.turn = turn;
        self.models = std::mem::take(&mut self.pending);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// SPEC-0368 AK-38: names are cleaned and cut, lists bounded, a missing figure stays missing;
    /// a turn without a notice has no use and leaves the limits with their time.
    #[test]
    fn only_what_was_reported_is_kept() {
        let mut r = Reported::default();
        r.notice(
            &json!({"models": [{"model": "\u{1b}[31msonnet\u{1b}[0m", "output_tokens": 5}, "no object"],
                "limits": vec![json!({"window": "w".repeat(200), "status": "allowed", "used_percent": 73}); 20],
                "extra_usage": true}),
            1,
            100,
        );
        assert!(r.models.is_empty() && r.turn == 0, "the turn still runs");
        r.turn_ended(1);
        let sonnet = ModelUse {
            model: "sonnet".into(),
            output_tokens: Some(5),
            ..ModelUse::default()
        };
        assert_eq!(r.models, [sonnet]);
        assert_eq!((r.limits.len(), r.limits[0].window.len()), (8, 60));
        assert_eq!(
            (r.limits[0].used_percent, r.limits[0].resets_at),
            (Some(73), None)
        );
        assert!(r.extra_usage);
        r.turn_ended(2);
        assert!(r.models.is_empty());
        assert_eq!((r.turn, r.limits_turn, r.limits_at), (2, 1, 100));
        assert_eq!(r.limits.len(), 8);
    }
}
