//! Records of the knowledge graph and their checks (`SPEC-0372` behaviours 1–8, 11, 12, 15).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Longest key of a node (behaviour 2).
pub const MAX_KEY: usize = 300;
/// Longest label (behaviour 2).
pub const MAX_LABEL: usize = 200;
/// Longest text (behaviour 2).
pub const MAX_TEXT: usize = 2000;
/// Properties per record at most (behaviours 2, 3).
pub const MAX_PROPS: usize = 20;
/// Longest property name.
pub const MAX_PROP_NAME: usize = 40;
/// Longest property value.
pub const MAX_PROP_VALUE: usize = 500;
/// Longest name and version of an agent or tool (behaviour 5).
pub const MAX_ACTOR: usize = 80;
/// Longest source (behaviour 5).
pub const MAX_SOURCE: usize = 300;
/// Longest revision (behaviour 5).
pub const MAX_REVISION: usize = 80;
/// Longest basis of a trust level (behaviour 6).
pub const MAX_BASIS: usize = 500;
/// Pieces of evidence at most (behaviour 6).
pub const MAX_EVIDENCE: usize = 20;
/// Longest piece of evidence.
pub const MAX_EVIDENCE_LEN: usize = 300;
/// Longest reason of a retraction (behaviour 12).
pub const MAX_REASON: usize = 300;

macro_rules! kinds {
    ($(#[$doc:meta])* $name:ident { $($(#[$vdoc:meta])* $variant:ident = $text:literal,)+ }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            $($(#[$vdoc])* $variant,)+
        }

        impl $name {
            /// Every kind, in the spec's order.
            pub const ALL: &'static [$name] = &[$($name::$variant,)+];

            /// The name as written in the file.
            pub fn name(self) -> &'static str {
                match self {
                    $($name::$variant => $text,)+
                }
            }

            /// The kind named `name`.
            pub fn parse(name: &str) -> Option<$name> {
                $name::ALL.iter().copied().find(|k| k.name() == name)
            }
        }
    };
}

kinds!(
    /// The kind of a node (behaviour 2).
    NodeKind {
        /// A file of the workspace.
        File = "file",
        /// A module or package of the workspace.
        Module = "module",
        /// A symbol: a type, function, field.
        Symbol = "symbol",
        /// A database schema.
        Schema = "schema",
        /// A table or view.
        Table = "table",
        /// A commit.
        Commit = "commit",
        /// A test.
        Test = "test",
        /// An external package.
        Dependency = "dependency",
        /// A concept of the domain.
        Concept = "concept",
        /// A convention of the project.
        Convention = "convention",
        /// A decision.
        Decision = "decision",
        /// A known pitfall.
        Pitfall = "pitfall",
        /// A memory entry (behaviour 27).
        Memory = "memory",
    }
);

kinds!(
    /// The kind of an edge (behaviour 3).
    EdgeKind {
        /// The from node contains the to node.
        Contains = "contains",
        /// The from node defines the to node.
        Defines = "defines",
        /// The from node refers to the to node.
        References = "references",
        /// The from node depends on the to node.
        DependsOn = "depends_on",
        /// The from node tests the to node.
        Tests = "tests",
        /// The from node changed in the to commit.
        ChangedIn = "changed_in",
        /// The from node implements the to node.
        Implements = "implements",
        /// The from node documents the to node.
        Documents = "documents",
        /// A convention, decision or pitfall applies to the to node.
        AppliesTo = "applies_to",
        /// The from node is about the to node.
        About = "about",
        /// The from node supersedes the to node.
        Supersedes = "supersedes",
        /// The from node contradicts the to node.
        Contradicts = "contradicts",
        /// Any other relation.
        Related = "related",
    }
);

/// How far a record can be trusted (behaviour 6); the order is from weakest to strongest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Content from outside the person's control.
    Untrusted,
    /// An agent's conclusion: a hypothesis.
    Inferred,
    /// Taken by a deterministic analysis from the workspace's own content at a revision.
    Checked,
    /// The person wrote or confirmed it.
    Confirmed,
}

impl Level {
    /// The name as written in the file.
    pub fn name(self) -> &'static str {
        match self {
            Level::Untrusted => "untrusted",
            Level::Inferred => "inferred",
            Level::Checked => "checked",
            Level::Confirmed => "confirmed",
        }
    }
}

/// Who writes (behaviour 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind {
    /// The person.
    Person,
    /// An agent, by its client name.
    Agent,
    /// A Ferris IDEA analysis, by its name.
    Tool,
}

/// The actor of a version or a retraction (behaviour 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Actor {
    /// Person, agent or tool.
    pub kind: ActorKind,
    /// The agent's client name or the tool's name; none for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

impl Actor {
    /// The person.
    pub fn person() -> Actor {
        Actor {
            kind: ActorKind::Person,
            name: None,
            version: None,
        }
    }

    /// The highest level this actor writes (behaviour 7).
    pub fn highest(&self) -> Level {
        match self.kind {
            ActorKind::Person => Level::Confirmed,
            ActorKind::Tool => Level::Checked,
            ActorKind::Agent => Level::Inferred,
        }
    }
}

/// Where a version came from (behaviour 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    /// Who wrote it.
    pub actor: Actor,
    /// What it came from.
    pub source: String,
    /// When the store recorded it, in seconds since the Unix epoch.
    pub recorded: u64,
    /// The commit or schema version it was taken from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

/// For which time a version holds (behaviour 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Validity {
    /// The first second it holds.
    pub from: u64,
    /// The first second it no longer holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
}

/// A trust level with its reasons (behaviour 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trust {
    /// The level.
    pub level: Level,
    /// Why the level holds.
    pub basis: String,
    /// What it rests on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<String>,
}

/// A record was wrong (behaviour 12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Retraction {
    /// When.
    pub at: u64,
    /// By whom.
    pub by: Actor,
    /// Why.
    pub reason: String,
}

/// One version of a record (behaviours 5, 6, 9, 11, 12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// 1 for the first version.
    pub version: u32,
    /// The label; nodes only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The text; nodes only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Properties by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, String>,
    /// Where it came from.
    pub provenance: Provenance,
    /// For which time it holds.
    pub validity: Validity,
    /// How far it can be trusted and why.
    pub trust: Trust,
    /// Set when it was wrong.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retracted: Option<Retraction>,
}

impl State {
    /// Whether this version holds at `t` (behaviour 11): within its validity and not retracted.
    pub fn holds_at(&self, t: u64) -> bool {
        self.retracted.is_none()
            && self.validity.from <= t
            && self.validity.until.is_none_or(|u| t < u)
    }
}

/// A node (behaviour 2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    /// `n<k>`.
    pub id: String,
    /// Its kind.
    pub kind: NodeKind,
    /// What it names within its kind.
    pub key: String,
    /// The current version.
    pub current: State,
    /// The previous versions, newest last (behaviour 9).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<State>,
    /// Older versions dropped from the history.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub history_dropped: u32,
}

/// An edge (behaviour 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    /// `e<k>`.
    pub id: String,
    /// Its kind.
    pub kind: EdgeKind,
    /// The id of the node it starts at.
    pub from: String,
    /// The id of the node it ends at.
    pub to: String,
    /// The current version.
    pub current: State,
    /// The previous versions, newest last (behaviour 9).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<State>,
    /// Older versions dropped from the history.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub history_dropped: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The number of `id` with `prefix` (`n12` → 12).
pub fn id_number(id: &str, prefix: char) -> Option<u64> {
    id.strip_prefix(prefix)?.parse().ok().filter(|n| *n > 0)
}

fn plain(field: &str, s: &str, min: usize, max: usize) -> Result<(), String> {
    let n = s.chars().count();
    if n < min || n > max {
        return Err(format!(
            "the {field} must have {min} to {max} characters, not {n}"
        ));
    }
    if s.chars().any(char::is_control) {
        return Err(format!("the {field} must not hold control characters"));
    }
    Ok(())
}

fn secret(field: &str, s: &str, has_secret: &dyn Fn(&str) -> bool) -> Result<(), String> {
    if has_secret(s) {
        return Err(format!(
            "the {field} holds what looks like a secret (a token, key, password or credentials); the knowledge graph never keeps secrets"
        ));
    }
    Ok(())
}

/// Bounds and secrets of a key (behaviours 2 and 15).
pub fn check_key(key: &str, has_secret: &dyn Fn(&str) -> bool) -> Result<(), String> {
    plain("key", key, 1, MAX_KEY)?;
    secret("key", key, has_secret)
}

fn check_actor(field: &str, a: &Actor, has_secret: &dyn Fn(&str) -> bool) -> Result<(), String> {
    match (a.kind, &a.name) {
        (ActorKind::Person, Some(_)) => return Err(format!("the {field} names no person")),
        (ActorKind::Agent | ActorKind::Tool, None) => {
            return Err(format!("the {field} needs the agent's or tool's name"));
        }
        (_, Some(name)) => {
            plain(&format!("{field} name"), name, 1, MAX_ACTOR)?;
            secret(&format!("{field} name"), name, has_secret)?;
        }
        (ActorKind::Person, None) => {}
    }
    if let Some(v) = &a.version {
        plain(&format!("{field} version"), v, 1, MAX_ACTOR)?;
        secret(&format!("{field} version"), v, has_secret)?;
    }
    Ok(())
}

/// Bounds and secrets of a version (behaviours 2, 3, 5, 6, 11, 12, 15); a node's version has a
/// label, an edge's neither label nor text. The message never holds the secret.
pub fn check_state(s: &State, node: bool, has_secret: &dyn Fn(&str) -> bool) -> Result<(), String> {
    match (&s.label, node) {
        (Some(l), true) => {
            plain("label", l, 1, MAX_LABEL)?;
            secret("label", l, has_secret)?;
        }
        (None, true) => return Err("a node needs a label".into()),
        (Some(_), false) => return Err("an edge has no label".into()),
        (None, false) => {}
    }
    if let Some(t) = &s.text {
        if !node {
            return Err("an edge has no text".into());
        }
        let n = t.chars().count();
        if n > MAX_TEXT {
            return Err(format!(
                "the text must have at most {MAX_TEXT} characters, not {n}"
            ));
        }
        if t.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
            return Err(
                "the text must not hold control characters but line breaks and tabs".into(),
            );
        }
        secret("text", t, has_secret)?;
    }
    if s.properties.len() > MAX_PROPS {
        return Err(format!("at most {MAX_PROPS} properties"));
    }
    for (name, value) in &s.properties {
        let named = !name.is_empty()
            && name.chars().count() <= MAX_PROP_NAME
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if !named {
            return Err(format!(
                "a property name must have 1 to {MAX_PROP_NAME} letters, digits, `-`, `_` or `.`"
            ));
        }
        plain(&format!("property {name}"), value, 0, MAX_PROP_VALUE)?;
        secret("property name", name, has_secret)?;
        secret(&format!("property {name}"), value, has_secret)?;
    }
    let p = &s.provenance;
    check_actor("actor", &p.actor, has_secret)?;
    plain("source", &p.source, 1, MAX_SOURCE)?;
    secret("source", &p.source, has_secret)?;
    if let Some(r) = &p.revision {
        plain("revision", r, 1, MAX_REVISION)?;
        secret("revision", r, has_secret)?;
    }
    if s.validity.until.is_some_and(|u| u <= s.validity.from) {
        return Err("the end of validity must come after its start".into());
    }
    plain("basis", &s.trust.basis, 1, MAX_BASIS)?;
    secret("basis", &s.trust.basis, has_secret)?;
    if s.trust.evidence.len() > MAX_EVIDENCE {
        return Err(format!("at most {MAX_EVIDENCE} pieces of evidence"));
    }
    for e in &s.trust.evidence {
        plain("evidence", e, 1, MAX_EVIDENCE_LEN)?;
        secret("evidence", e, has_secret)?;
    }
    if s.trust.level > p.actor.highest() {
        return Err(format!(
            "{} cannot write `{}`: the highest level it writes is `{}`",
            actor_words(&p.actor),
            s.trust.level.name(),
            p.actor.highest().name()
        ));
    }
    if s.trust.level == Level::Checked && (s.trust.evidence.is_empty() || p.revision.is_none()) {
        return Err("`checked` needs at least one piece of evidence and a revision".into());
    }
    if let Some(r) = &s.retracted {
        check_actor("retracting actor", &r.by, has_secret)?;
        plain("reason", &r.reason, 1, MAX_REASON)?;
        secret("reason", &r.reason, has_secret)?;
    }
    Ok(())
}

/// "an agent", "a tool", "the person".
pub fn actor_words(a: &Actor) -> &'static str {
    match a.kind {
        ActorKind::Person => "the person",
        ActorKind::Agent => "an agent",
        ActorKind::Tool => "a tool",
    }
}

/// Whether `source` is a URL, which makes a version `untrusted` (behaviour 7).
pub fn is_url(source: &str) -> bool {
    let s = source.trim_start().to_ascii_lowercase();
    s.starts_with("http://") || s.starts_with("https://")
}
