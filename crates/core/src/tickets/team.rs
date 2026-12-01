//! Identities, roles, capability profiles and the review gate (`SPEC-0360` behaviours 1–11,
//! ROADMAP M12.1): who did a change (actor and origin), the project's team in `team.toml` beside
//! the items, what each role may do, the user's confirmation of agents' elevated roles from a
//! repository store, and the review by another identity that `done` needs when the team asks for
//! it.
//!
//! Roles are data of the project and never grant a right of `SPEC-0053`; the rights stay in the
//! user's grant file. The checks here run inside the model's `plan_*` functions, so they hold for
//! every caller.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    Actor, Comment, Event, Loaded, Plan, State, Store, StoreKind, Ticket, beside_grant_file,
    canonical, check_text, new_id, now_ms, take_envelope, toml_string, write_atomic,
};
use crate::permissions::inside_workspace;

/// The envelope kind of `team.toml` (behaviour 5).
pub const TEAM_KIND: &str = "work-team";
/// The team file in the store's folder.
pub const TEAM_FILE: &str = "team.toml";
/// The log of team changes beside it (behaviour 9).
pub const TEAM_EVENTS: &str = "team-events.jsonl";
/// The user's confirmations of agents' roles from repository stores, beside the grant file
/// (behaviour 8).
pub const CONFIRMED_FILE: &str = "team-confirmed.toml";
/// Characters of one part of an origin, a program or a model (behaviour 1).
pub const ORIGIN_MAX: usize = 80;
/// Capabilities of one profile (behaviour 7).
pub const CAPABILITIES_MAX: usize = 20;
/// Characters of one capability.
pub const CAPABILITY_MAX: usize = 40;

/// Where a change came from besides its actor: the program, the model and the host (behaviour 1).
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    /// The MCP client's name and version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    /// The model, from the agent's profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The machine's short host name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
}

impl Origin {
    /// Whether no part is known.
    pub fn is_empty(&self) -> bool {
        self.program.is_none() && self.model.is_none() && self.host.is_none()
    }

    /// The origin with every part cut to [`ORIGIN_MAX`] characters without control characters,
    /// empty parts left out.
    pub fn cleaned(&self) -> Origin {
        let clean = |v: &Option<String>| {
            v.as_deref()
                .map(|s| {
                    s.chars()
                        .filter(|c| !c.is_control())
                        .take(ORIGIN_MAX)
                        .collect::<String>()
                        .trim()
                        .to_owned()
                })
                .filter(|s| !s.is_empty())
        };
        Origin {
            program: clean(&self.program),
            model: clean(&self.model),
            host: clean(&self.host),
        }
    }

    /// The JSON of an event line, `None` when empty.
    pub fn to_json(&self) -> Option<Value> {
        (!self.is_empty()).then(|| json!(self))
    }

    /// Reads the `origin` of a line; anything else than an object of the known parts is ignored.
    pub fn from_json(v: Option<&Value>) -> Option<Origin> {
        let o: Origin = serde_json::from_value(v?.clone()).ok()?;
        let o = o.cleaned();
        (!o.is_empty()).then_some(o)
    }
}

/// The machine's short host name (without domain), read once; `None` when unknown (behaviour 3).
pub fn host_name() -> Option<String> {
    static HOST: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    HOST.get_or_init(|| {
        let full = std::env::var("HOSTNAME").ok().or_else(|| {
            let out = std::process::Command::new("hostname").output().ok()?;
            Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        })?;
        let short = full.split('.').next().unwrap_or("").trim().to_owned();
        (!short.is_empty() && !short.chars().any(char::is_control)).then_some(short)
    })
    .clone()
}

named_enum! {
    /// The part someone plays in a project (behaviour 4), from most to least.
    Role {
        /// The Project Owner; escalations go to owners.
        Owner = "owner",
        /// Maintains the project.
        Maintainer = "maintainer",
        /// Works on items.
        Contributor = "contributor",
        /// Reviews and comments.
        Reviewer = "reviewer",
        /// Reads.
        Viewer = "viewer",
    }
}

impl Role {
    /// Creates, edits and moves items.
    pub fn may_edit(self) -> bool {
        matches!(self, Role::Owner | Role::Maintainer | Role::Contributor)
    }

    /// Comments and posts messages.
    pub fn may_post(self) -> bool {
        self != Role::Viewer
    }

    /// Reviews (behaviour 10).
    pub fn may_review(self) -> bool {
        matches!(self, Role::Owner | Role::Maintainer | Role::Reviewer)
    }

    /// A role an agent holds from a repository store only with the user's confirmation
    /// (behaviour 8).
    pub fn needs_confirmation(self) -> bool {
        matches!(self, Role::Owner | Role::Maintainer | Role::Reviewer)
    }
}

named_enum! {
    /// The model tier of an agent's profile (ADR-0023 rule 13).
    Tier {
        /// Fast and cheap.
        Light = "light",
        /// The default.
        Standard = "standard",
        /// For planning, hard bugs, architecture and review.
        Strong = "strong",
    }
}

/// What an agent is good at (behaviour 7). It describes; it grants nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    /// The client name it is expected to use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    /// Its model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Its model tier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<Tier>,
    /// What it can do, sorted.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub capabilities: BTreeSet<String>,
}

impl Profile {
    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        self.program.is_none()
            && self.model.is_none()
            && self.tier.is_none()
            && self.capabilities.is_empty()
    }

    fn check(&self) -> Result<(), String> {
        for (field, v) in [("program", &self.program), ("model", &self.model)] {
            if let Some(v) = v {
                let n = v.chars().count();
                if n == 0 || n > ORIGIN_MAX || v.chars().any(char::is_control) {
                    return Err(format!(
                        "`{field}` has 1 to {ORIGIN_MAX} characters without control characters"
                    ));
                }
            }
        }
        if self.capabilities.len() > CAPABILITIES_MAX {
            return Err(format!(
                "a profile has at most {CAPABILITIES_MAX} capabilities"
            ));
        }
        for c in &self.capabilities {
            let ok = !c.is_empty()
                && c.chars().count() <= CAPABILITY_MAX
                && c.chars()
                    .all(|ch| ch.is_alphanumeric() || ch == '-' || ch == '_');
            if !ok {
                return Err(format!(
                    "a capability is 1 to {CAPABILITY_MAX} letters, digits, `-` or `_`: `{c}`"
                ));
            }
        }
        Ok(())
    }
}

/// The team's switches (behaviour 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Policy {
    /// `done` needs a counting review (behaviour 11).
    pub review_before_done: bool,
    /// Only a person's review counts.
    pub review_by_person: bool,
    /// The host is part of the origin (behaviour 3).
    pub record_host: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            review_before_done: false,
            review_by_person: false,
            record_host: true,
        }
    }
}

/// The project's team, as in `team.toml` (behaviour 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Team {
    /// The switches.
    pub policy: Policy,
    /// The role of a person the team does not name.
    pub default_person: Role,
    /// The role of an agent the team does not name.
    pub default_agent: Role,
    /// Roles of named identities.
    pub roles: BTreeMap<Actor, Role>,
    /// Profiles of agents.
    pub agents: BTreeMap<Actor, Profile>,
}

impl Default for Team {
    fn default() -> Self {
        Team {
            policy: Policy::default(),
            default_person: Role::Owner,
            default_agent: Role::Contributor,
            roles: BTreeMap::new(),
            agents: BTreeMap::new(),
        }
    }
}

impl Team {
    /// The role written for `actor`, else the default for its kind.
    pub fn written_role(&self, actor: &Actor) -> Role {
        self.roles.get(actor).copied().unwrap_or(if actor.agent {
            self.default_agent
        } else {
            self.default_person
        })
    }

    /// The origin of a change by `actor` through `program`: the model from its profile, the host
    /// unless the policy says no (behaviour 3).
    pub fn origin_for(&self, actor: &Actor, program: Option<String>) -> Origin {
        Origin {
            program,
            model: self.agents.get(actor).and_then(|p| p.model.clone()),
            host: if self.policy.record_host {
                host_name()
            } else {
                None
            },
        }
        .cleaned()
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawPolicy {
    review_before_done: Option<bool>,
    review_by_person: Option<bool>,
    record_host: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawDefaults {
    person: Option<Role>,
    agent: Option<Role>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTeam {
    #[serde(default)]
    policy: RawPolicy,
    #[serde(default)]
    defaults: RawDefaults,
    #[serde(default)]
    roles: BTreeMap<String, Role>,
    #[serde(default)]
    agents: BTreeMap<String, Profile>,
}

/// Reads `team.toml` (behaviour 5).
pub fn parse_team(text: &str) -> Result<Team, String> {
    let mut table: toml::Table = toml::from_str(text).map_err(|e| e.message().to_owned())?;
    take_envelope(&mut table, TEAM_KIND, super::FORMAT)?;
    let raw: RawTeam = toml::Value::Table(table)
        .try_into()
        .map_err(|e: toml::de::Error| e.message().to_owned())?;
    let defaults = Policy::default();
    let mut team = Team {
        policy: Policy {
            review_before_done: raw
                .policy
                .review_before_done
                .unwrap_or(defaults.review_before_done),
            review_by_person: raw
                .policy
                .review_by_person
                .unwrap_or(defaults.review_by_person),
            record_host: raw.policy.record_host.unwrap_or(defaults.record_host),
        },
        default_person: raw.defaults.person.unwrap_or(Role::Owner),
        default_agent: raw.defaults.agent.unwrap_or(Role::Contributor),
        ..Team::default()
    };
    for (k, role) in raw.roles {
        team.roles.insert(Actor::parse(&k)?, role);
    }
    for (k, profile) in raw.agents {
        let a = Actor::parse(&k)?;
        if !a.agent {
            return Err(format!("`[agents]` names agents only: `{k}`"));
        }
        profile.check().map_err(|e| format!("{k}: {e}"))?;
        team.agents.insert(a, profile);
    }
    Ok(team)
}

/// `team.toml` of `team`: the envelope, then policy, defaults, roles and profiles, keys sorted and
/// one entry per line (behaviour 5).
pub fn team_toml(team: &Team) -> String {
    let p = &team.policy;
    let mut out = format!(
        "[ferris-idea]\nkind = \"{TEAM_KIND}\"\nformat = {}\n\n[policy]\nreview_before_done = {}\n\nreview_by_person = {}\n\nrecord_host = {}\n\n[defaults]\nperson = \"{}\"\n\nagent = \"{}\"\n\n",
        super::FORMAT,
        p.review_before_done,
        p.review_by_person,
        p.record_host,
        team.default_person,
        team.default_agent
    );
    if !team.roles.is_empty() {
        out.push_str("[roles]\n");
        for (a, r) in &team.roles {
            out.push_str(&format!("{} = \"{r}\"\n\n", toml_string(&a.to_string())));
        }
    }
    for (a, prof) in &team.agents {
        out.push_str(&format!("[agents.{}]\n", toml_string(&a.to_string())));
        if let Some(v) = &prof.program {
            out.push_str(&format!("program = {}\n\n", toml_string(v)));
        }
        if let Some(v) = &prof.model {
            out.push_str(&format!("model = {}\n\n", toml_string(v)));
        }
        if let Some(v) = prof.tier {
            out.push_str(&format!("tier = \"{v}\"\n\n"));
        }
        if !prof.capabilities.is_empty() {
            out.push_str("capabilities = [\n");
            for c in &prof.capabilities {
                out.push_str(&format!("  {},\n", toml_string(c)));
            }
            out.push_str("]\n\n");
        }
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Confirmations of agents' roles from repository stores (behaviour 8)
// ---------------------------------------------------------------------------------------------

/// The confirmation file beside `grant_file`.
pub fn confirmed_file(grant_file: &Path) -> PathBuf {
    beside_grant_file(grant_file, CONFIRMED_FILE)
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfirmedFile {
    #[serde(default)]
    confirmed: Vec<ConfirmedEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfirmedEntry {
    path: PathBuf,
    agent: Actor,
    role: Role,
}

/// The agents' roles the user confirmed for the workspace `root` in `file`; none when the file
/// lies inside the workspace or cannot be read.
pub fn load_confirmed(file: &Path, root: &Path) -> BTreeSet<(Actor, Role)> {
    if inside_workspace(file, root) {
        return BTreeSet::new();
    }
    let Some(parsed) = std::fs::read_to_string(file)
        .ok()
        .and_then(|t| toml::from_str::<ConfirmedFile>(&t).ok())
    else {
        return BTreeSet::new();
    };
    let root = canonical(root);
    parsed
        .confirmed
        .into_iter()
        .filter(|c| canonical(&c.path) == root)
        .map(|c| (c.agent, c.role))
        .collect()
}

/// Records that the user confirmed `agent` as `role` for `root` in `file`, replacing an earlier
/// confirmation of that agent there.
pub fn save_confirmed(file: &Path, root: &Path, agent: &Actor, role: Role) -> Result<(), String> {
    if inside_workspace(file, root) {
        return Err(format!(
            "{} lies inside the workspace; confirmations are never written there",
            file.display()
        ));
    }
    let mut parsed: ConfirmedFile = match std::fs::read_to_string(file) {
        Ok(text) => toml::from_str(&text).map_err(|e| {
            format!(
                "{}: {}; nothing was changed, fix the file first",
                file.display(),
                e.message()
            )
        })?,
        Err(_) => ConfirmedFile::default(),
    };
    let root = canonical(root);
    parsed
        .confirmed
        .retain(|c| !(canonical(&c.path) == root && &c.agent == agent));
    parsed.confirmed.push(ConfirmedEntry {
        path: root,
        agent: agent.clone(),
        role,
    });
    parsed
        .confirmed
        .sort_by(|a, b| (&a.path, &a.agent).cmp(&(&b.path, &b.agent)));
    let text = toml::to_string(&parsed).map_err(|e| e.to_string())?;
    write_atomic(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

// ---------------------------------------------------------------------------------------------
// Roles in the store
// ---------------------------------------------------------------------------------------------

/// What an action needs of a role (behaviour 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Create, edit or move an item.
    Edit,
    /// Comment or post a message.
    Post,
    /// Review an item.
    Review,
}

impl Action {
    fn allowed(self, role: Role) -> bool {
        match self {
            Action::Edit => role.may_edit(),
            Action::Post => role.may_post(),
            Action::Review => role.may_review(),
        }
    }

    fn what(self) -> &'static str {
        match self {
            Action::Edit => "create, edit or move items",
            Action::Post => "comment or post messages",
            Action::Review => "review items",
        }
    }
}

/// An identity's role as it counts in a store (behaviours 4, 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct EffectiveRole {
    /// The role that counts.
    pub role: Role,
    /// The role the team names, when it does not count yet for lack of the user's confirmation.
    pub unconfirmed: Option<Role>,
}

impl Store {
    /// The team of the store: the default team without `team.toml`, an error when it cannot be
    /// read (behaviour 5).
    pub fn team(&self) -> Result<Team, String> {
        let file = self.root.join(TEAM_FILE);
        match std::fs::read_to_string(&file) {
            Ok(text) => parse_team(&text).map_err(|e| {
                format!(
                    "{}: {e}; nothing is written to this store until a person fixes the team file",
                    file.display()
                )
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Team::default()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        }
    }

    /// The store with the user's confirmations of agents' roles (behaviour 8).
    pub fn with_confirmed(mut self, confirmed: BTreeSet<(Actor, Role)>) -> Self {
        self.confirmed = confirmed;
        self
    }

    /// The role of `actor` that counts in this store (behaviours 4, 8).
    pub fn role_of(&self, team: &Team, actor: &Actor) -> EffectiveRole {
        let role = team.written_role(actor);
        if actor.agent
            && self.kind == StoreKind::Repository
            && role.needs_confirmation()
            && !self.confirmed.contains(&(actor.clone(), role))
        {
            return EffectiveRole {
                role: Role::Contributor,
                unconfirmed: Some(role),
            };
        }
        EffectiveRole {
            role,
            unconfirmed: None,
        }
    }

    /// The team, when `actor`'s role allows `action`; else why not (behaviour 4).
    pub fn require_role(&self, actor: &Actor, action: Action) -> Result<Team, String> {
        let team = self.team()?;
        let r = self.role_of(&team, actor);
        if !action.allowed(r.role) {
            let note = r
                .unconfirmed
                .map(|u| {
                    format!(
                        " (the team names it `{u}`, which counts only once the user confirms it on this machine)"
                    )
                })
                .unwrap_or_default();
            return Err(format!(
                "{actor} is `{}` in this project{note}, and a `{}` cannot {} (SPEC-0360 behaviour 4)",
                r.role,
                r.role,
                action.what()
            ));
        }
        Ok(team)
    }

    /// Why a review of `t` by `reviewer` would not count for the gate, or `None` when it would
    /// (behaviour 11).
    pub fn review_disqualified(&self, team: &Team, t: &Ticket, reviewer: &Actor) -> Option<String> {
        if t.item.assignee.as_ref() == Some(reviewer) {
            return Some(format!("{reviewer} is its assignee"));
        }
        if workers(&t.events).contains(&reviewer.to_string()) {
            return Some(format!("{reviewer} did the work"));
        }
        let r = self.role_of(team, reviewer);
        if !r.role.may_review() {
            return Some(format!("{reviewer} is `{}`, who cannot review", r.role));
        }
        if team.policy.review_by_person && reviewer.agent {
            return Some(format!(
                "{reviewer} is no person, and the team counts only a person's review"
            ));
        }
        None
    }

    /// Whether `t` may move to `done` under the gate (behaviour 11).
    pub fn review_gate(&self, team: &Team, t: &Ticket) -> Result<(), String> {
        if !team.policy.review_before_done {
            return Ok(());
        }
        let head = format!(
            "{} needs an approving review after its move to in_review by someone who did not do the work (SPEC-0360 behaviour 11)",
            t.key
        );
        let Some(since) = last_state(&t.events, State::InReview) else {
            return Err(format!("{head}; it was never in review"));
        };
        let reviews: Vec<(&Event, &str)> = t.events[since..]
            .iter()
            .filter(|e| e.field == "review")
            .filter_map(|e| Some((e, e.new.get("verdict")?.as_str()?)))
            .collect();
        let start = reviews
            .iter()
            .rposition(|(_, v)| *v == "changes")
            .map_or(0, |i| i + 1);
        let mut why = Vec::new();
        if start > 0 {
            why.push(format!("{} asked for changes", reviews[start - 1].0.actor));
        }
        for (e, verdict) in &reviews[start..] {
            if *verdict != "approve" {
                continue;
            }
            let Ok(reviewer) = Actor::parse(&e.actor) else {
                continue;
            };
            match self.review_disqualified(team, t, &reviewer) {
                None => return Ok(()),
                Some(w) => why.push(w),
            }
        }
        if why.is_empty() {
            why.push("there is no review yet".into());
        }
        Err(format!("{head}; {}", why.join("; ")))
    }

    /// Plans a review of the item `key` by `actor` (behaviour 10): a `review` line, and a comment
    /// when `text` is not empty.
    pub fn plan_review(
        &self,
        loaded: &Loaded,
        key: &str,
        approve: bool,
        text: &str,
        actor: &Actor,
        now: u64,
    ) -> Result<Plan, String> {
        actor.check()?;
        self.require_role(actor, Action::Review)?;
        let t = loaded.resolve(key)?;
        if t.item.state != State::InReview {
            return Err(format!(
                "{} is `{}`; only an item in `in_review` is reviewed",
                t.key, t.item.state
            ));
        }
        let mut events = Vec::new();
        let mut comment = None;
        if !text.is_empty() {
            check_text("text", text, 1)?;
            let c = Comment {
                id: new_id(now_ms()),
                author: actor.clone(),
                created: now,
                text: text.to_owned(),
            };
            events.push(self.event(actor, now, "comment", Value::Null, json!(c.id)));
            comment = Some(c);
        }
        let verdict = if approve { "approve" } else { "changes" };
        events.push(self.event(
            actor,
            now,
            "review",
            Value::Null,
            json!({"verdict": verdict, "comment": comment.as_ref().map(|c| &c.id)}),
        ));
        Ok(Plan {
            item: t.item.clone(),
            description: None,
            comment,
            events,
            approval_needed: Vec::new(),
            created: false,
        })
    }

    fn event(&self, actor: &Actor, now: u64, field: &str, old: Value, new: Value) -> Event {
        Event {
            id: new_id(now_ms()),
            time: now,
            actor: actor.to_string(),
            field: field.into(),
            old,
            new,
            approved_by: None,
            origin: None,
        }
    }
}

/// The index of the last move of the log to `state`.
fn last_state(events: &[Event], state: State) -> Option<usize> {
    events
        .iter()
        .rposition(|e| e.field == "state" && e.new.as_str() == Some(state.name()))
}

/// The actors who moved the item to `in_progress` or `in_review` since its last move to `ready`
/// (behaviour 11).
fn workers(events: &[Event]) -> BTreeSet<String> {
    let since = last_state(events, State::Ready).map_or(0, |i| i + 1);
    events[since..]
        .iter()
        .filter(|e| {
            e.field == "state"
                && matches!(
                    e.new.as_str(),
                    Some(s) if s == State::InProgress.name() || s == State::InReview.name()
                )
        })
        .map(|e| e.actor.clone())
        .collect()
}

impl Plan {
    /// Records `origin` on every line the plan writes (behaviour 2).
    pub fn stamp(&mut self, origin: &Origin) {
        let origin = origin.cleaned();
        if origin.is_empty() {
            return;
        }
        for e in &mut self.events {
            e.origin = Some(origin.clone());
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Changing the team (behaviour 9)
// ---------------------------------------------------------------------------------------------

/// One change of the team.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TeamChange {
    /// The role of an identity; `None` removes its entry.
    Role(Actor, Option<Role>),
    /// The profile of an agent; an empty profile removes it.
    Profile(Actor, Profile),
    /// One switch of the policy by name.
    Policy(String, bool),
    /// The default role of persons (`false`) or agents (`true`).
    Default(bool, Role),
}

/// A planned change of the team.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TeamPlan {
    /// The team after the change.
    pub team: Team,
    /// The line of `team-events.jsonl`.
    pub event: Value,
    /// Whether a person must confirm it: always for an agent.
    pub approval_needed: bool,
    /// The agent and role to record as confirmed by the user (behaviour 8).
    pub confirms: Option<(Actor, Role)>,
}

impl Store {
    /// Plans `change` of the team by `actor` at `now` with `origin`.
    pub fn plan_team(
        &self,
        change: TeamChange,
        actor: &Actor,
        origin: &Origin,
        now: u64,
    ) -> Result<TeamPlan, String> {
        actor.check()?;
        let before = self.team()?;
        let mut team = before.clone();
        let mut confirms = None;
        let (field, subject, old, new) = match change {
            TeamChange::Role(who, role) => {
                let old = team.roles.get(&who).copied();
                match role {
                    Some(r) => {
                        team.roles.insert(who.clone(), r);
                        if who.agent && r.needs_confirmation() {
                            confirms = Some((who.clone(), r));
                        }
                    }
                    None => {
                        team.roles.remove(&who);
                    }
                }
                ("role", who.to_string(), json!(old), json!(role))
            }
            TeamChange::Profile(who, profile) => {
                if !who.agent {
                    return Err(format!("only agents have a profile, not {who}"));
                }
                profile.check()?;
                let old = team.agents.get(&who).cloned();
                if profile.is_empty() {
                    team.agents.remove(&who);
                } else {
                    team.agents.insert(who.clone(), profile.clone());
                }
                let new = (!profile.is_empty()).then_some(profile);
                ("profile", who.to_string(), json!(old), json!(new))
            }
            TeamChange::Policy(name, value) => {
                let p = &mut team.policy;
                let slot = match name.as_str() {
                    "review_before_done" => &mut p.review_before_done,
                    "review_by_person" => &mut p.review_by_person,
                    "record_host" => &mut p.record_host,
                    other => {
                        return Err(format!(
                            "no policy `{other}`; there are review_before_done, review_by_person, record_host"
                        ));
                    }
                };
                let old = *slot;
                *slot = value;
                ("policy", name, json!(old), json!(value))
            }
            TeamChange::Default(agent, role) => {
                let slot = if agent {
                    &mut team.default_agent
                } else {
                    &mut team.default_person
                };
                let old = *slot;
                *slot = role;
                let subject = if agent { "agent" } else { "person" };
                ("defaults", subject.to_owned(), json!(old), json!(role))
            }
        };
        if team == before {
            return Err("nothing would change".into());
        }
        let mut event = json!({
            "id": new_id(now_ms()),
            "time": super::rfc3339(now),
            "actor": actor.to_string(),
            "field": field,
            "subject": subject,
            "old": old,
            "new": new,
        });
        if let Some(o) = origin.cleaned().to_json() {
            event["origin"] = o;
        }
        Ok(TeamPlan {
            team,
            event,
            approval_needed: actor.agent,
            confirms,
        })
    }

    /// Writes `plan`: `team.toml`, its line of `team-events.jsonl`, and the user's confirmation
    /// in `confirm_file` for a repository store. A plan that needs a person is refused unless
    /// `approved`.
    pub fn apply_team(
        &self,
        plan: &TeamPlan,
        approved: bool,
        confirm_file: Option<&Path>,
    ) -> Result<(), String> {
        if plan.approval_needed && !approved {
            return Err(
                "changing the team needs a person's confirmation; nothing was written".into(),
            );
        }
        let io = |what: &str, e: std::io::Error| format!("{what}: {e}");
        std::fs::create_dir_all(&self.root).map_err(|e| io("store", e))?;
        write_atomic(&self.root.join(TEAM_FILE), team_toml(&plan.team))
            .map_err(|e| io(TEAM_FILE, e))?;
        let mut event = plan.event.clone();
        if approved {
            event["approved_by"] = json!(super::APPROVER);
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.root.join(TEAM_EVENTS))
            .map_err(|e| io(TEAM_EVENTS, e))?;
        f.write_all(format!("{event}\n").as_bytes())
            .map_err(|e| io(TEAM_EVENTS, e))?;
        if let (Some((agent, role)), Some(file), StoreKind::Repository) =
            (&plan.confirms, confirm_file, self.kind)
        {
            let root = self
                .root
                .parent()
                .and_then(Path::parent)
                .ok_or("the repository store lies in no workspace")?;
            save_confirmed(file, root, agent, *role)?;
        }
        Ok(())
    }
}
