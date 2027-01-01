//! A budget across agents (`SPEC-0348` v9.6 behaviours 62–65, ROADMAP M19.6/M19.7): the person's
//! `[budget]` table caps the use of all agents of the host and of the agents each MCP caller
//! started. The host keeps the sums and refuses starts and prompts beyond them; every refusal is a
//! line of the agent log.
//!
//! Security: only the person's file sets the table (it lies outside the workspace, no tool writes
//! it), a file with a problem never lifts it, and the sums never go down while the host runs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::adapter::BUDGET_MAX;
use super::{canon, lock, unix_now};

/// The `[budget]` table of `agent-host.toml` (behaviour 62).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BudgetLimits {
    /// The use of all agents of the host, in millionths of a US dollar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_micros: Option<u64>,
    /// The use of the agents one MCP caller started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_conductor_micros: Option<u64>,
    /// The percentage of its conductor's unallocated budget a delegate gets as its share
    /// (`SPEC-0367` v2 behaviour 11); needs `per_conductor_micros`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_percent: Option<u64>,
    /// Tool calls one agent session may make (`SPEC-0367` v2 behaviour 10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_calls: Option<u64>,
    /// Files one agent session may write.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_files: Option<u64>,
    /// Seconds one agent session may run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_seconds: Option<u64>,
}

/// The highest session cap of calls and files (`SPEC-0367` v2 behaviour 10).
pub const SESSION_COUNT_MAX: u64 = 1_000_000;
/// The highest session cap of running time: a week.
pub const SESSION_SECONDS_MAX: u64 = 7 * 24 * 3600;

impl BudgetLimits {
    /// Nothing set.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// A cap of money is set (behaviour 62).
    pub fn has_money(&self) -> bool {
        self.total_micros.is_some() || self.per_conductor_micros.is_some()
    }

    /// Checks the bounds (behaviour 62, `SPEC-0367` v2 behaviours 10 and 11).
    pub fn check(&self) -> Result<(), String> {
        for (name, v, max) in [
            ("total_micros", self.total_micros, BUDGET_MAX),
            (
                "per_conductor_micros",
                self.per_conductor_micros,
                BUDGET_MAX,
            ),
            ("share_percent", self.share_percent, 100),
            ("session_calls", self.session_calls, SESSION_COUNT_MAX),
            ("session_files", self.session_files, SESSION_COUNT_MAX),
            ("session_seconds", self.session_seconds, SESSION_SECONDS_MAX),
        ] {
            if v.is_some_and(|v| !(1..=max).contains(&v)) {
                return Err(format!("budget.{name} must be 1 to {max}"));
            }
        }
        if self.share_percent.is_some() && self.per_conductor_micros.is_none() {
            return Err("budget.share_percent needs budget.per_conductor_micros".into());
        }
        Ok(())
    }

    /// Why `used` is at a session cap, if it is (`SPEC-0367` v2 behaviour 10).
    pub fn session_over(&self, used: &kept::SessionUse) -> Option<String> {
        [
            ("tool calls", used.calls, self.session_calls),
            ("files written", used.files, self.session_files),
            (
                "seconds of running time",
                used.seconds,
                self.session_seconds,
            ),
        ]
        .into_iter()
        .find_map(|(what, n, cap)| {
            cap.filter(|cap| n >= *cap).map(|cap| {
                format!(
                    "the session budget is used up: {n} of {cap} {what} (SPEC-0367 behaviour 10)"
                )
            })
        })
    }
}

/// The tables last read per workspace (behaviour 62) and the sums file beside them (v9.7
/// behaviour 66).
static LIMITS: LazyLock<Mutex<HashMap<PathBuf, (BudgetLimits, PathBuf)>>> =
    LazyLock::new(Default::default);

/// Takes the person's table for workspace `root`, as `host_file` was read without a problem;
/// without a cap the host makes a missing sums file (behaviour 66).
pub(super) fn take(root: &Path, limits: BudgetLimits, host_file: &Path) {
    let sums = kept::sums_file(host_file);
    if limits.is_empty() {
        kept::make_if_missing(&sums);
    }
    let root = canon(root);
    if !limits.has_money() {
        kept::accept_unpriced(&sums, &root);
    }
    lock(&LIMITS).insert(root, (limits, sums));
}

/// Whether `seconds` of running time are at the cap set for the canonical `root`, in words.
pub(super) fn seconds_over(root: &Path, seconds: u64) -> Option<String> {
    let limits = lock(&LIMITS).get(root).map(|(l, _)| *l)?;
    limits.session_over(&kept::SessionUse {
        seconds,
        ..Default::default()
    })
}

/// The workspaces whose table was read from `host_file`.
pub(super) fn read_from(host_file: &Path) -> Vec<PathBuf> {
    let sums = kept::sums_file(host_file);
    let all = lock(&LIMITS);
    let of = all.iter().filter(|(_, (_, s))| *s == sums);
    of.map(|(root, _)| root.clone()).collect()
}

/// The reported use of one turn in millionths of a US dollar; `None` when it is not known
/// (behaviour 52: no report, an entry without `cost_micros` or in another currency).
pub(super) fn cost(usage: Option<&Value>) -> Option<u64> {
    let entries = usage.and_then(Value::as_array).filter(|a| !a.is_empty())?;
    entries.iter().try_fold(0u64, |sum, e| {
        match (e["cost_micros"].as_u64(), e["currency"].as_str()) {
            (Some(c), Some("USD")) => Some(sum.saturating_add(c)),
            _ => None,
        }
    })
}

/// Whether a turn reported its use, but not all of it with a price in USD (v10.7 behaviour 69).
pub(super) fn without_price(usage: Option<&Value>) -> bool {
    cost(usage).is_none()
        && usage
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty())
}

/// The sums of one host (behaviour 63): in the kept file once the settings folder is known,
/// else in memory.
pub struct Ledger {
    root: PathBuf,
    memory: Mutex<kept::Sums>,
    /// Changes not written yet, oldest first (v10 behaviour 68).
    pending: Mutex<Vec<Kept>>,
}

/// A change of the sums.
enum Kept {
    Add(String, u64),
    /// A turn without a price, and whether a cap was set (v10.7 behaviour 69).
    Unpriced(String, bool),
    /// The caller started the agent; with the conductor's cap and the share percentage, the
    /// agent gets its share (`SPEC-0367` v2 behaviour 11).
    Record(String, String, Option<(u64, u64)>),
    Use(String, kept::SessionUse),
    Release(String),
}

impl Kept {
    fn apply(&self, s: &mut kept::Sums) {
        match self {
            Kept::Add(id, cost) => s.add(id, *cost),
            Kept::Unpriced(id, capped) => s.unpriced(id, *capped),
            Kept::Record(id, caller, split) => {
                s.record(id, caller);
                if let Some((cap, percent)) = split {
                    let share = (s.unallocated(caller, *cap).saturating_mul(*percent) / 100).max(1);
                    s.shares.insert(
                        id.clone(),
                        kept::Share {
                            caller: caller.clone(),
                            share_micros: share,
                            spent_micros: 0,
                        },
                    );
                }
            }
            Kept::Use(key, more) => s.use_session(key, *more),
            Kept::Release(id) => {
                s.shares.remove(id);
            }
        }
    }
}

impl Ledger {
    /// The sums of the host of workspace `root`.
    pub(super) fn new(root: PathBuf) -> Self {
        Ledger {
            root,
            memory: Mutex::new(kept::Sums::default()),
            pending: Mutex::new(Vec::new()),
        }
    }

    fn table(&self) -> Option<(BudgetLimits, PathBuf)> {
        lock(&LIMITS).get(&self.root).cloned()
    }

    fn limits(&self) -> BudgetLimits {
        self.table().map(|t| t.0).unwrap_or_default()
    }

    /// The sums now: read again from the kept file (behaviour 66).
    fn sums(&self) -> Result<kept::Sums, String> {
        match self.table() {
            Some((_, file)) => kept::read(&file, &self.root),
            None => Ok(lock(&self.memory).clone()),
        }
    }

    /// Changes the sums with the changes not written yet before it; what cannot be written is
    /// kept and logged, never dropped (behaviours 66, 68).
    fn change(&self, id: &str, change: Option<Kept>) {
        let Some((_, file)) = self.table() else {
            if let Some(c) = change {
                c.apply(&mut lock(&self.memory));
            }
            return;
        };
        let mut pending = lock(&self.pending);
        pending.extend(change);
        if pending.is_empty() {
            return;
        }
        let items = std::mem::take(&mut *pending);
        if let Err(why) = kept::update(&file, &self.root, |s| items.iter().for_each(|k| k.apply(s)))
        {
            *pending = items;
            let line = json!({"time": unix_now(), "agent": id, "action": "budget",
                              "failed": "count", "reason": why});
            let _ = crate::log_agent_action(&self.root, &line);
        }
    }

    /// Writes the changes not written yet; whether none is left (behaviour 68).
    fn written(&self, id: &str) -> bool {
        self.change(id, None);
        lock(&self.pending).is_empty()
    }

    /// Records that MCP caller `caller` started hosted agent `id`.
    pub(super) fn conducted(&self, id: &str, caller: &str) {
        let l = self.limits();
        let split = l.per_conductor_micros.zip(l.share_percent);
        self.change(
            id,
            Some(Kept::Record(id.to_owned(), caller.to_owned(), split)),
        );
    }

    /// Hosted agent `id` ended: its share goes back to its conductor (`SPEC-0367` v2
    /// behaviour 11).
    pub(super) fn released(&self, id: &str) {
        if self.limits().share_percent.is_some() {
            self.change(id, Some(Kept::Release(id.to_owned())));
        }
    }

    /// Whether a session budget is set (`SPEC-0367` v2 behaviour 10).
    pub(super) fn has_session_caps(&self) -> bool {
        let l = self.limits();
        l.session_calls.is_some() || l.session_files.is_some() || l.session_seconds.is_some()
    }

    /// Whether the running time of a session has a cap.
    pub(super) fn has_running_time_cap(&self) -> bool {
        self.limits().session_seconds.is_some()
    }

    /// Adds `more` to the use of session `key` of hosted agent `id`, with `unkept` seconds not
    /// added yet; why the session is at a cap, logged as a refusal of its `what` (`SPEC-0367` v2
    /// behaviour 10). Use that cannot be counted or read counts as the cap reached.
    pub(super) fn use_session(
        &self,
        id: &str,
        key: &str,
        more: Option<kept::SessionUse>,
        unkept: u64,
        what: &str,
    ) -> Option<String> {
        let l = self.limits();
        let why = if self.written(id) {
            self.change(id, more.map(|m| Kept::Use(key.to_owned(), m)));
            match self.sums() {
                Ok(s) if self.written(id) => {
                    let mut used = s.session(key);
                    used.seconds = used.seconds.saturating_add(unkept);
                    l.session_over(&used)?
                }
                Ok(_) => "the use of the session could not be counted, so its budget counts as used up (SPEC-0367 behaviour 10)".into(),
                Err(why) => format!("the sums of the session budgets are lost ({why}), so they count as used up (SPEC-0367 behaviour 10)"),
            }
        } else {
            "the use of the session could not be counted, so its budget counts as used up (SPEC-0367 behaviour 10)".into()
        };
        let caller = self.sums().ok().and_then(|s| s.caller_of(id));
        self.log(id, what, caller.as_deref(), &why);
        Some(why)
    }

    /// Adds a turn's use of `id` (behaviour 63); why `id` takes no further prompt when the use
    /// is unknown while a budget across agents is set, logged as a refusal of its prompts.
    pub(super) fn charge(&self, id: &str, cost: Option<u64>) -> Option<String> {
        let Some(c) = cost else {
            if !self.limits().has_money() {
                return None;
            }
            let why = "its last turn reported no use in USD, so the budget across agents cannot be checked".to_owned();
            let caller = self.sums().ok().and_then(|s| s.caller_of(id));
            self.log(id, "prompt", caller.as_deref(), &why);
            return Some(why);
        };
        self.change(id, Some(Kept::Add(id.to_owned(), c)));
        None
    }

    /// Counts a turn of `id` that reported its use without a price in USD (v10.7 behaviour 69).
    pub(super) fn unpriced(&self, id: &str) {
        let capped = self.limits().has_money();
        self.change(id, Some(Kept::Unpriced(id.to_owned(), capped)));
    }

    /// Why a start or prompt for `caller` is refused now, and the caller when its own budget is
    /// the reason (behaviour 64).
    fn over(&self, agent: &str, caller: Option<&str>) -> Option<(String, Option<String>)> {
        let l = self.limits();
        if !l.has_money() {
            return None;
        }
        // v10 behaviour 68: use not counted yet counts as the cap reached.
        if !self.written(agent) {
            return Some((
                "use of agents could not be counted yet, so the budget across agents counts as used up (SPEC-0348 behaviour 68)".into(),
                None,
            ));
        }
        // v9.7 behaviour 66: sums that cannot be read count as the cap reached.
        let s = match self.sums() {
            Ok(s) => s,
            Err(why) => {
                return Some((
                    format!(
                        "the sums of the budget across agents are lost ({why}), so it counts as used up (SPEC-0348 behaviour 66)"
                    ),
                    None,
                ));
            }
        };
        // v10.7 behaviour 69: what was spent is not known, so no cap can be judged by it.
        let (unknown, by) = match (l.total_micros, caller) {
            (Some(_), _) => (s.unjudged.values().sum(), None),
            (None, Some(c)) => (s.unjudged.get(c).copied().unwrap_or(0), Some(c.to_owned())),
            (None, None) => (0, None),
        };
        if unknown > 0 {
            let turns = if unknown == 1 {
                "1 turn".into()
            } else {
                format!("{unknown} turns")
            };
            return Some((
                format!(
                    "{turns} reported no price in USD, so it is not known what was spent and the budget across agents counts as used up, until agent-host.toml is read once without a budget (SPEC-0348 behaviour 69)"
                ),
                by,
            ));
        }
        if let Some(cap) = l.total_micros.filter(|cap| s.total_micros >= *cap) {
            return Some((
                format!(
                    "the budget across agents is used up: {} of {cap} millionths of a US dollar spent (SPEC-0348 behaviour 64)",
                    s.total_micros
                ),
                None,
            ));
        }
        // SPEC-0367 v2 behaviour 11: a delegate's own share.
        if let Some(share) = s
            .shares
            .get(agent)
            .filter(|h| h.spent_micros >= h.share_micros)
        {
            return Some((
                format!(
                    "its share of the budget of `{}` is used up: {} of {} millionths of a US dollar spent (SPEC-0367 behaviour 11)",
                    share.caller, share.spent_micros, share.share_micros
                ),
                Some(share.caller.clone()),
            ));
        }
        let caller = caller?;
        let spent = s.conductors.get(caller).copied().unwrap_or(0);
        let cap = l.per_conductor_micros.filter(|cap| spent >= *cap)?;
        Some((
            format!(
                "the budget of the agents `{caller}` started is used up: {spent} of {cap} millionths of a US dollar spent (SPEC-0348 behaviour 64)"
            ),
            Some(caller.to_owned()),
        ))
    }

    /// Refuses a start of configured agent `agent` by `caller` (`None`: the person) beyond a
    /// budget, or of an agent that does not report its use while one is set; logged.
    pub(super) fn refuse_start(
        &self,
        agent: &str,
        caller: Option<&str>,
        reports_use: bool,
    ) -> Result<(), String> {
        let why = match self
            .over(agent, caller)
            .or_else(|| self.no_share_left(caller?))
        {
            Some(w) => w,
            None if !reports_use && self.limits().has_money() => (
                format!(
                    "agent `{agent}` does not report its use, so the budget across agents could not be checked (SPEC-0348 behaviour 63)"
                ),
                None,
            ),
            None => return Ok(()),
        };
        self.log(agent, "start", caller, &why.0);
        Err(why.0)
    }

    /// Why `caller` can give no further delegate a share: its running delegates hold all of its
    /// budget that is not spent (`SPEC-0367` v2 behaviour 11).
    fn no_share_left(&self, caller: &str) -> Option<(String, Option<String>)> {
        let l = self.limits();
        let cap = l
            .per_conductor_micros
            .filter(|_| l.share_percent.is_some())?;
        let s = self.sums().ok()?;
        (s.unallocated(caller, cap) == 0).then(|| {
            (
                format!(
                    "the budget of the agents `{caller}` started is held in full as shares of its running agents (SPEC-0367 behaviour 11)"
                ),
                Some(caller.to_owned()),
            )
        })
    }

    /// Refuses a prompt to hosted agent `id` beyond a budget; logged.
    pub(super) fn refuse_prompt(&self, id: &str) -> Result<(), String> {
        let caller = self.sums().ok().and_then(|s| s.caller_of(id));
        let Some((why, by)) = self.over(id, caller.as_deref()) else {
            return Ok(());
        };
        self.log(id, "prompt", by.as_deref(), &why);
        Err(why)
    }

    fn log(&self, agent: &str, refused: &str, caller: Option<&str>, reason: &str) {
        let mut line = json!({
            "time": unix_now(),
            "agent": agent,
            "action": "budget",
            "refused": refused,
            "reason": reason,
        });
        if let Some(c) = caller {
            line["caller"] = json!(c);
        }
        // A refusal that cannot be logged is still a refusal.
        let _ = crate::log_agent_action(&self.root, &line);
    }

    /// The budget, the total and each caller's sum (behaviour 65).
    pub fn view(&self) -> Value {
        let l = self.limits();
        let mut v = match self.sums() {
            Ok(s) => json!({
                "spent_micros": s.total_micros,
                "conductors": s
                    .conductors
                    .iter()
                    .map(|(c, v)| (c.clone(), json!({"spent_micros": v})))
                    .collect::<serde_json::Map<_, _>>(),
            }),
            Err(why) => json!({"problem": why}),
        };
        // SPEC-0367 v2 behaviour 13: the shares and the sessions' use.
        if let Ok(s) = self.sums() {
            let unjudged: u64 = s.unjudged.values().sum();
            for (name, n) in [
                ("unpriced_turns", s.unpriced_turns),
                ("unjudged_turns", unjudged),
            ] {
                if n > 0 {
                    v[name] = json!(n);
                }
            }
            if !s.shares.is_empty() {
                v["shares"] = json!(s.shares);
            }
            if !s.sessions.is_empty() {
                v["sessions"] = s
                    .sessions
                    .iter()
                    .map(|(k, u)| json!({"session": k, "calls": u.calls, "files": u.files, "seconds": u.seconds}))
                    .collect();
            }
        }
        if let Some(t) = l.total_micros {
            v["total_micros"] = json!(t);
        }
        for (name, value) in [
            ("per_conductor_micros", l.per_conductor_micros),
            ("share_percent", l.share_percent),
            ("session_calls", l.session_calls),
            ("session_files", l.session_files),
            ("session_seconds", l.session_seconds),
        ] {
            if let Some(x) = value {
                v[name] = json!(x);
            }
        }
        v
    }
}

pub mod kept;

#[cfg(test)]
mod tests;
