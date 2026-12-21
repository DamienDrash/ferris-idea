//! The agent adapter layer (`SPEC-0348` v8 behaviours 49–53, ROADMAP M11.3, ADR-0013 rule 4):
//! every configured agent gets an adapter record chosen by Ferris IDEA from its program, which
//! declares the agent's features; the person's `[agent.adapter]` table may declare the report of
//! use for a program Ferris IDEA does not know, deny features, restrict the kinds of tool calls
//! and set a budget of reported use. The host offers and allows only what is effective.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::AgentDef;
use super::claude_adapter::{ADAPTERS, PLAN_AGENT};

/// A feature an adapter record declares (behaviour 49).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    /// The agent reports its tool calls.
    ToolCalls,
    /// It asks before acting (`session/request_permission`).
    PermissionRequests,
    /// Its tool calls carry the diff of a proposed edit.
    Diffs,
    /// Its turn can be stopped (`session/cancel`).
    Cancel,
    /// Session modes it offers can be switched.
    Modes,
    /// Models it offers can be switched.
    Models,
    /// It signs in through its own methods.
    SignIn,
    /// Its saved session can be loaded again.
    LoadSession,
    /// It takes Ferris IDEA's MCP server over stdio in `session/new`.
    IdeTools,
    /// It reports a turn's use (`SPEC-0344` behaviour 29).
    Usage,
}

impl Feature {
    /// What every ACP record declares (behaviour 49).
    pub const ACP: [Feature; 9] = [
        Feature::ToolCalls,
        Feature::PermissionRequests,
        Feature::Diffs,
        Feature::Cancel,
        Feature::Modes,
        Feature::Models,
        Feature::SignIn,
        Feature::LoadSession,
        Feature::IdeTools,
    ];
    /// How the host keeps an agent in view: never denied (behaviour 50).
    pub const KEPT: [Feature; 4] = [
        Feature::ToolCalls,
        Feature::PermissionRequests,
        Feature::Diffs,
        Feature::Cancel,
    ];
}

impl std::fmt::Display for Feature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let v = serde_json::to_value(self).unwrap_or_default();
        f.write_str(v.as_str().unwrap_or_default())
    }
}

/// How an agent is connected (behaviour 49).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Connection {
    /// The agent's own program speaks ACP.
    NativeAcp,
    /// An adapter program speaks ACP for the agent.
    AcpAdapter,
    /// Ferris IDEA's own adapter.
    BuiltIn,
    /// A program Ferris IDEA does not know, spoken to over ACP.
    Acp,
    /// A program that takes one prompt and ends, without ACP (v9 behaviour 55).
    HeadlessCli,
    /// An interactive program in a confined terminal, without ACP (v9.4 behaviour 60).
    ConfinedTerminal,
}

/// An agent's adapter record (behaviour 49).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Record {
    /// `gemini`, `antigravity`, `claude-code`, `codex`, `claude-agent` or `generic`.
    pub kind: &'static str,
    /// How it is connected.
    pub connection: Connection,
    /// What it declares.
    pub features: BTreeSet<Feature>,
}

/// The ACP tool kinds (behaviour 51).
pub const TOOL_KINDS: [&str; 10] = [
    "read",
    "edit",
    "delete",
    "move",
    "search",
    "execute",
    "think",
    "fetch",
    "switch_mode",
    "other",
];

/// The largest budget, in millionths of a US dollar (behaviour 52).
pub const BUDGET_MAX: u64 = 1_000_000_000_000;

/// The `[agent.adapter]` table (behaviour 50).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterSettings {
    /// Features the person adds to a `generic` record: only `usage`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declares: Vec<Feature>,
    /// Features taken away.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deny: Vec<Feature>,
    /// The tool kinds the agent may use; absent: every kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_kinds: Option<Vec<String>>,
    /// The budget of reported use per process, in millionths of a US dollar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_micros: Option<u64>,
    /// `[agent.adapter.headless]`: the agent is a headless CLI (v9 behaviour 55).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headless: Option<super::headless::HeadlessSettings>,
    /// `[agent.adapter.terminal]`: the agent runs in a confined terminal (v9.4 behaviour 60).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<super::headless::HeadlessSettings>,
}

impl AdapterSettings {
    /// Nothing set.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The table of an agent under the rule of a headless CLI: a headless CLI's or a terminal
    /// agent's (v9 behaviour 55, v9.4 behaviour 60).
    pub fn confined(&self) -> Option<&super::headless::HeadlessSettings> {
        self.headless.as_ref().or(self.terminal.as_ref())
    }
}

/// The record of `def`, from its program's file name and its arguments (behaviour 49).
pub fn record(def: &AgentDef) -> Record {
    let file = def
        .command
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if def.adapter.confined().is_some() {
        let kind = match file {
            "claude" => "claude-code",
            "codex" => "codex",
            "gemini" => "gemini",
            _ => "generic",
        };
        return Record {
            kind,
            connection: if def.adapter.headless.is_some() {
                Connection::HeadlessCli
            } else {
                Connection::ConfinedTerminal
            },
            features: [Feature::Cancel].into(),
        };
    }
    let built_in =
        def.id == PLAN_AGENT && def.args.first().map(String::as_str) == Some("claude-acp");
    let (kind, connection) = match file {
        "gemini" => ("gemini", Connection::NativeAcp),
        "agy" => ("antigravity", Connection::NativeAcp),
        f if ADAPTERS.contains(&f) => ("claude-code", Connection::AcpAdapter),
        "codex-acp" => ("codex", Connection::AcpAdapter),
        _ if built_in => ("claude-agent", Connection::BuiltIn),
        _ => ("generic", Connection::Acp),
    };
    let mut features: BTreeSet<Feature> = Feature::ACP.into_iter().collect();
    if built_in {
        features.insert(Feature::Usage);
    }
    Record {
        kind,
        connection,
        features,
    }
}

/// Checks `def`'s `[agent.adapter]` table (behaviours 50–52).
pub fn check(def: &AgentDef) -> Result<(), String> {
    let s = &def.adapter;
    let id = &def.id;
    if !s.declares.is_empty() && record(def).kind != "generic" {
        return Err(format!(
            "agent `{id}`: `adapter.declares` is for programs Ferris IDEA does not know; this one's record is fixed"
        ));
    }
    if let Some(f) = s.declares.iter().find(|f| **f != Feature::Usage) {
        return Err(format!(
            "agent `{id}`: `adapter.declares` takes only `usage`, not `{f}`"
        ));
    }
    if let Some(f) = s.deny.iter().find(|f| Feature::KEPT.contains(f)) {
        return Err(format!(
            "agent `{id}`: `{f}` cannot be denied, the host keeps the agent in view with it"
        ));
    }
    if let Some(kinds) = &s.tool_kinds {
        let mut seen = BTreeSet::new();
        if let Some(k) = kinds
            .iter()
            .find(|k| !TOOL_KINDS.contains(&k.as_str()) || !seen.insert(k.as_str()))
        {
            return Err(format!(
                "agent `{id}`: `adapter.tool_kinds` names `{k}` twice or no tool kind ({})",
                TOOL_KINDS.join(", ")
            ));
        }
    }
    if let Some(b) = s.budget_micros {
        if !(1..=BUDGET_MAX).contains(&b) {
            return Err(format!(
                "agent `{id}`: `adapter.budget_micros` must be 1 to {BUDGET_MAX}"
            ));
        }
        if !Effective::of(def).allows(Feature::Usage) {
            return Err(format!(
                "agent `{id}`: a budget needs the feature `usage`, which its adapter does not declare"
            ));
        }
    }
    Ok(())
}

/// What a hosted agent is offered and allowed (behaviour 50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effective {
    /// The record's features, plus `declares`, minus `deny`.
    pub features: BTreeSet<Feature>,
    /// The tool kinds it may use; `None`: every kind.
    pub tool_kinds: Option<BTreeSet<String>>,
    /// Its budget, in millionths of a US dollar.
    pub budget_micros: Option<u64>,
}

impl Effective {
    /// The effective features and limits of `def`.
    pub fn of(def: &AgentDef) -> Self {
        let s = &def.adapter;
        let mut features = record(def).features;
        features.extend(s.declares.iter().copied());
        features.retain(|f| !s.deny.contains(f));
        Effective {
            features,
            tool_kinds: s.tool_kinds.as_ref().map(|k| k.iter().cloned().collect()),
            budget_micros: s.budget_micros,
        }
    }

    /// The narrower of `self` and the limits `before` of the process a resume replaces
    /// (v8.1 behaviour 54): the features both allow, the tool kinds both allow and the smaller
    /// budget, so a resume never widens what the agent may do or spend.
    pub fn meet(mut self, before: &Effective) -> Self {
        self.features.retain(|f| before.features.contains(f));
        self.tool_kinds = match (self.tool_kinds, &before.tool_kinds) {
            (None, b) => b.clone(),
            (Some(a), None) => Some(a),
            (Some(a), Some(b)) => Some(a.intersection(b).cloned().collect()),
        };
        self.budget_micros = match (self.budget_micros, before.budget_micros) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        self
    }

    /// Whether `feature` is effective.
    pub fn allows(&self, feature: Feature) -> bool {
        self.features.contains(&feature)
    }

    /// The refusal of agent `id`'s use of `feature` when it is not effective.
    pub fn require(&self, id: &str, feature: Feature) -> Result<(), String> {
        if self.allows(feature) {
            Ok(())
        } else {
            Err(format!(
                "agent `{id}`: its adapter does not allow `{feature}` (SPEC-0348 behaviour 50)"
            ))
        }
    }

    /// Whether a tool call of `kind` is allowed; no kind counts as `other` (behaviour 51).
    pub fn kind_allowed(&self, kind: &str) -> bool {
        let kind = if kind.is_empty() { "other" } else { kind };
        self.tool_kinds.as_ref().is_none_or(|k| k.contains(kind))
    }

    /// The allowed kinds in words.
    pub fn kinds_words(&self) -> String {
        match &self.tool_kinds {
            Some(k) if k.is_empty() => "no tool calls".into(),
            Some(k) => k.iter().cloned().collect::<Vec<_>>().join(", "),
            None => "every kind".into(),
        }
    }
}

/// Why a resumed agent with a budget takes no prompt when the process it replaces is not known
/// to this host (v8.1 behaviour 54).
pub const UNKNOWN_BEFORE_RESUME: &str = "its use before this resume is not known to this host (Ferris IDEA started again since, or the ended agent is no longer kept), so its budget cannot be checked";

/// The use and the refusal a resumed agent starts with (v8.1 behaviour 54): those of the process
/// it replaces, `before`, checked against the budget the resume keeps; without `before` an agent
/// with a budget is refused at once.
pub(super) fn carried(
    budget: Option<u64>,
    before: Option<(u64, Option<String>)>,
) -> (u64, Option<String>) {
    match (budget, before) {
        (_, Some((spent, Some(why)))) => (spent, Some(why)),
        (Some(b), Some((spent, None))) if spent >= b => (
            spent,
            Some(format!(
                "it reached its budget: {spent} of {b} millionths of a US dollar spent"
            )),
        ),
        (_, Some((spent, None))) => (spent, None),
        (Some(_), None) => (0, Some(UNKNOWN_BEFORE_RESUME.into())),
        (None, None) => (0, None),
    }
}

/// Adds a turn's reported use to `spent` (behaviour 52) and says why further prompts are
/// refused: the budget is reached, or the use is unknown. `usage` is the report's list, `None`
/// for an answer with an error.
pub(super) fn charge(budget: u64, spent: &mut u64, usage: Option<&Value>) -> Option<String> {
    let Some(entries) = usage.and_then(Value::as_array).filter(|a| !a.is_empty()) else {
        return Some("its last turn reported no use, so its budget cannot be checked".into());
    };
    for e in entries {
        match (e["cost_micros"].as_u64(), e["currency"].as_str()) {
            (Some(c), Some("USD")) => *spent = spent.saturating_add(c),
            _ => {
                return Some(
                    "its last turn reported use without a price in USD, so its budget cannot be checked"
                        .into(),
                );
            }
        }
    }
    (*spent >= budget).then(|| {
        format!("it reached its budget: {spent} of {budget} millionths of a US dollar spent")
    })
}

#[cfg(test)]
pub(super) mod tests;
