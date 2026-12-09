//! The model of the capability registry (ADR-0037, `SPEC-0361`): what one capability promises its
//! callers, how its contract may evolve within a major version, and the pinned snapshot that CI
//! compares against. The registry itself is generated where the operations are declared (the
//! MCP tool modules, ADR-0035); this module knows no tool and no protocol.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A capability's version, `major.minor.0`. Within one major version a capability changes only
/// compatibly; the minor counts compatible changes (behaviour 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    /// Raised only by an incompatible change asked for by name (behaviour 11).
    pub major: u32,
    /// Raised by a compatible change of the contract.
    pub minor: u32,
}

impl Version {
    /// The version of a capability that was never pinned.
    pub const FIRST: Version = Version { major: 1, minor: 0 };

    /// The next minor version.
    pub fn minor_up(self) -> Version {
        Version {
            major: self.major,
            minor: self.minor + 1,
        }
    }

    /// The next major version.
    pub fn major_up(self) -> Version {
        Version {
            major: self.major + 1,
            minor: 0,
        }
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.0", self.major, self.minor)
    }
}

impl std::str::FromStr for Version {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let number = |p: &str| p.parse::<u32>().map_err(|_| format!("not a version: {s}"));
        match s.split('.').collect::<Vec<_>>().as_slice() {
            [major, minor, "0"] => Ok(Version {
                major: number(major)?,
                minor: number(minor)?,
            }),
            _ => Err(format!("not a version `major.minor.0`: {s}")),
        }
    }
}

impl Serialize for Version {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// How a call asks for a dry run (behaviour 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRun {
    /// The argument: `dry_run` or `apply`.
    pub argument: String,
    /// Whether a call that leaves the argument out is a dry run.
    pub by_default: bool,
}

/// One capability: a stable id and everything a caller may rely on (behaviours 1 to 7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Capability {
    /// `domain.name`, never given to another operation (behaviour 2).
    pub id: String,
    /// The MCP tool that carries it.
    pub tool: String,
    /// The arguments its tool is called with, fixed: one value of a split tool's operation
    /// argument, `null` for the call without it (v3 behaviour 25); empty for the tool's own
    /// capability.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub binds: BTreeMap<String, Value>,
    /// Its version (behaviour 9).
    pub version: Version,
    /// The JSON schema of its input, without prose (behaviour 3).
    pub input: Value,
    /// The JSON schema of its structured output, when it declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Value>,
    /// What it changes; empty when it only reads (behaviour 4).
    pub changes: Vec<String>,
    /// What it reaches while reading.
    pub reaches: Vec<String>,
    /// How a call asks for a dry run; `None` when every call is real.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dry_run: Option<DryRun>,
    /// The rights and checks a call must pass; empty for a reading capability (behaviour 6).
    pub rights: Vec<String>,
    /// The stable error codes a call may answer (behaviour 7).
    pub errors: Vec<String>,
    /// Retired: kept in the snapshot so that its id is never given to another operation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub retired: bool,
    /// Its old ids, answered for a transition period (behaviour 18).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<Alias>,
    /// Deprecated: the coarse capability of a split tool, answered until its day (v3 behaviour
    /// 27).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecated: Option<Deprecated>,
}

/// The day until which a deprecated capability is answered at least (v3 behaviour 27).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deprecated {
    /// The day `YYYY-MM-DD`.
    pub until: String,
}

/// An old id of a capability, still answered until its day (behaviour 18).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alias {
    /// The old id.
    pub id: String,
    /// The day `YYYY-MM-DD` until which the old id is answered at least.
    pub until: String,
    /// Dropped after its day: no longer answered, kept so that it is never given again
    /// (behaviour 20).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dropped: bool,
}

/// The shortest transition period of an alias, in days (behaviour 18).
pub const TRANSITION_DAYS: i64 = 180;

impl Capability {
    /// The aliases still answered.
    pub fn live_aliases(&self) -> impl Iterator<Item = &Alias> {
        self.aliases.iter().filter(|a| !a.dropped)
    }

    /// What carries it: its tool, and the bound arguments when it is one value of a split tool
    /// (`git_stash{"action":"push"}`). The snapshot and the registry are matched by it.
    pub fn carrier(&self) -> String {
        if self.binds.is_empty() {
            self.tool.clone()
        } else {
            format!(
                "{}{}",
                self.tool,
                serde_json::to_string(&self.binds).unwrap_or_default()
            )
        }
    }
}

/// Whether `id` is `domain.verb`: two parts of lower-case letters, digits and `_`, each starting
/// with a letter (behaviour 2).
pub fn is_verb_id(id: &str) -> bool {
    let part = |p: &str| {
        p.starts_with(|c: char| c.is_ascii_lowercase())
            && p.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    id.split_once('.')
        .is_some_and(|(d, v)| part(d) && part(v) && !v.contains('.'))
}

/// One difference between two contracts of a capability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// Whether a caller written for the old contract may fail with the new one.
    pub breaking: bool,
    /// Where: `input.path`, `rights`, …
    pub at: String,
    /// What changed.
    pub what: String,
}

/// Keywords that describe and never constrain: changing them changes no contract.
const PROSE: &[&str] = &[
    "description",
    "title",
    "examples",
    "$schema",
    "$comment",
    "deprecated",
];

/// `schema` without its prose, at every depth (behaviour 3). Property names are kept even when
/// they read like a keyword.
pub fn without_prose(schema: &Value) -> Value {
    match schema {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(k, _)| !PROSE.contains(&k.as_str()))
                .map(|(k, v)| {
                    let v = match (k.as_str(), v.as_object()) {
                        ("properties" | "$defs" | "definitions", Some(named)) => Value::Object(
                            named
                                .iter()
                                .map(|(n, s)| (n.clone(), without_prose(s)))
                                .collect(),
                        ),
                        _ => without_prose(v),
                    };
                    (k.clone(), v)
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(without_prose).collect()),
        other => other.clone(),
    }
}

/// Which way data flows: callers send input (the new schema must accept all the old one
/// accepted) and read output (the new schema may produce only what the old one could).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Input,
    Output,
}

/// Lower bounds: raising one narrows what is allowed.
const LOWER: &[&str] = &[
    "minimum",
    "exclusiveMinimum",
    "minLength",
    "minItems",
    "minProperties",
];
/// Upper bounds: lowering one narrows what is allowed.
const UPPER: &[&str] = &[
    "maximum",
    "exclusiveMaximum",
    "maxLength",
    "maxItems",
    "maxProperties",
];
/// Keywords the rules understand; a change of any other keyword is breaking (behaviour 10).
const UNDERSTOOD: &[&str] = &[
    "type",
    "properties",
    "required",
    "enum",
    "items",
    "anyOf",
    "oneOf",
    "$ref",
    "$defs",
    "definitions",
    "additionalProperties",
    "default",
];

/// The schema `s` stands for when it is a local `$ref` into `root`.
fn resolved<'a>(mut s: &'a Value, root: &'a Value) -> &'a Value {
    for _ in 0..8 {
        let target = s
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|r| r.strip_prefix('#'))
            .and_then(|pointer| root.pointer(pointer));
        match target {
            Some(t) => s = t,
            None => return s,
        }
    }
    s
}

fn types(s: &Value) -> Option<BTreeSet<String>> {
    match s.get("type")? {
        Value::String(t) => Some(BTreeSet::from([t.clone()])),
        Value::Array(ts) => Some(
            ts.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
        ),
        _ => None,
    }
}

/// Whether every value of type `t` has a type among `ts`.
fn covered(t: &str, ts: &BTreeSet<String>) -> bool {
    ts.contains(t) || (t == "integer" && ts.contains("number"))
}

fn variants(s: &Value) -> Option<&Vec<Value>> {
    s.get("anyOf")
        .or_else(|| s.get("oneOf"))
        .and_then(Value::as_array)
}

fn values(s: &Value, key: &str) -> BTreeSet<String> {
    s.get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().map(Value::to_string).collect())
        .unwrap_or_default()
}

struct Comparison<'a> {
    old_root: &'a Value,
    new_root: &'a Value,
    out: Vec<Difference>,
}

/// Whether `s` refers to a definition anywhere.
fn has_ref(s: &Value) -> bool {
    match s {
        Value::Object(map) => map.contains_key("$ref") || map.values().any(has_ref),
        Value::Array(items) => items.iter().any(has_ref),
        _ => false,
    }
}

impl Comparison<'_> {
    fn same_definitions(&self) -> bool {
        ["$defs", "definitions"]
            .iter()
            .all(|k| self.old_root.get(k) == self.new_root.get(k))
    }

    fn note(&mut self, breaking: bool, at: &str, what: String) {
        self.out.push(Difference {
            breaking,
            at: at.to_owned(),
            what,
        });
    }

    fn schema(&mut self, old: &Value, new: &Value, flow: Flow, at: &str, depth: usize) {
        let (old, new) = (resolved(old, self.old_root), resolved(new, self.new_root));
        // Equal text is an equal schema unless it refers to definitions that changed.
        if depth > 32 || (old == new && (!has_ref(old) || self.same_definitions())) {
            return;
        }
        if variants(old).is_some() || variants(new).is_some() {
            return self.variants(old, new, flow, at, depth);
        }
        // On input a narrowing breaks callers; on output a widening does.
        let input = flow == Flow::Input;
        match (types(old), types(new)) {
            (Some(o), Some(n)) if o != n => {
                let (from, to) = if input { (&o, &n) } else { (&n, &o) };
                let lost: Vec<&String> = from.iter().filter(|t| !covered(t, to)).collect();
                self.note(!lost.is_empty(), at, format!("type {o:?} became {n:?}"));
            }
            (o, n) if o != n => self.note(true, at, "type added or removed".to_owned()),
            _ => {}
        }
        self.properties(old, new, flow, at, depth);
        let (oe, ne) = (values(old, "enum"), values(new, "enum"));
        if oe != ne {
            // No enum allows every value.
            let narrowed = match (oe.is_empty(), ne.is_empty()) {
                (true, false) => input,
                (false, true) => !input,
                _ if input => !oe.is_subset(&ne),
                _ => !ne.is_subset(&oe),
            };
            self.note(narrowed, at, format!("enum {oe:?} became {ne:?}"));
        }
        match (old.get("items"), new.get("items")) {
            (Some(o), Some(n)) => self.schema(o, n, flow, &format!("{at}[]"), depth + 1),
            (None, None) => {}
            _ => self.note(true, at, "`items` added or removed".to_owned()),
        }
        for key in LOWER.iter().chain(UPPER) {
            let (o, n) = (
                old.get(*key).and_then(Value::as_f64),
                new.get(*key).and_then(Value::as_f64),
            );
            let tighter = match (o, n) {
                (Some(o), Some(n)) if LOWER.contains(key) => n > o,
                (Some(o), Some(n)) => n < o,
                (None, Some(_)) => true,
                _ => false,
            };
            if o != n {
                self.note(tighter == input, at, format!("`{key}` {o:?} became {n:?}"));
            }
        }
        if input && old.get("default") != new.get("default") {
            self.note(true, at, "default changed".to_owned());
        }
        let open = |s: &Value| s.get("additionalProperties") != Some(&Value::Bool(false));
        if open(old) != open(new) {
            self.note(
                open(old) == input,
                at,
                "`additionalProperties` changed".to_owned(),
            );
        }
        let keys: BTreeSet<&String> = old
            .as_object()
            .into_iter()
            .chain(new.as_object())
            .flat_map(Map::keys)
            .filter(|k| {
                let k = k.as_str();
                !UNDERSTOOD.contains(&k) && !LOWER.contains(&k) && !UPPER.contains(&k)
            })
            .collect();
        for key in keys {
            if old.get(key) != new.get(key) {
                self.note(true, at, format!("`{key}` changed"));
            }
        }
    }

    fn properties(&mut self, old: &Value, new: &Value, flow: Flow, at: &str, depth: usize) {
        let empty = Map::new();
        let props = |s: &Value| s.get("properties").and_then(Value::as_object).cloned();
        let (op, np) = (
            props(old).unwrap_or_else(|| empty.clone()),
            props(new).unwrap_or(empty),
        );
        let (or, nr) = (values(old, "required"), values(new, "required"));
        let quoted = |n: &str| Value::String(n.to_owned()).to_string();
        for (name, o) in &op {
            let here = format!("{at}.{name}");
            let Some(n) = np.get(name) else {
                self.note(true, &here, "property removed".to_owned());
                continue;
            };
            self.schema(o, n, flow, &here, depth + 1);
            let (was, is) = (or.contains(&quoted(name)), nr.contains(&quoted(name)));
            if was != is {
                let breaking = if flow == Flow::Input { is } else { was };
                let now = if is {
                    "now required"
                } else {
                    "no longer required"
                };
                self.note(breaking, &here, now.to_owned());
            }
        }
        for name in np.keys().filter(|n| !op.contains_key(*n)) {
            let required = nr.contains(&quoted(name));
            self.note(
                flow == Flow::Input && required,
                &format!("{at}.{name}"),
                if required {
                    "required property added"
                } else {
                    "property added"
                }
                .to_owned(),
            );
        }
    }

    /// `anyOf`/`oneOf`, a plain schema counting as one variant: on input every old variant must
    /// still be accepted by a new one, on output every new variant must be one an old one allowed.
    fn variants(&mut self, old: &Value, new: &Value, flow: Flow, at: &str, depth: usize) {
        let list = |s: &Value| variants(s).cloned().unwrap_or_else(|| vec![s.clone()]);
        let (ov, nv) = (list(old), list(new));
        let (each, among) = match flow {
            Flow::Input => (&ov, &nv),
            Flow::Output => (&nv, &ov),
        };
        for (i, e) in each.iter().enumerate() {
            let found = among.iter().find_map(|a| {
                let (o, n) = if flow == Flow::Input { (e, a) } else { (a, e) };
                let mut inner = Comparison {
                    old_root: self.old_root,
                    new_root: self.new_root,
                    out: Vec::new(),
                };
                inner.schema(o, n, flow, at, depth + 1);
                (!inner.out.iter().any(|d| d.breaking)).then_some(inner.out)
            });
            match found {
                Some(found) => self.out.extend(found),
                None => self.note(
                    true,
                    at,
                    format!("variant {i} has no compatible counterpart"),
                ),
            }
        }
        if ov.len() != nv.len() {
            self.note(
                false,
                at,
                format!("{} variants became {}", ov.len(), nv.len()),
            );
        }
    }
}

/// Added entries of a list a caller must satisfy break callers; removed ones do not.
fn list_difference(
    old: &[String],
    new: &[String],
    at: &str,
    added_breaks: bool,
) -> Vec<Difference> {
    let added = new.iter().filter(|a| !old.contains(a)).map(|a| Difference {
        breaking: added_breaks,
        at: at.to_owned(),
        what: format!("`{a}` added"),
    });
    let removed = old.iter().filter(|r| !new.contains(r)).map(|r| Difference {
        breaking: false,
        at: at.to_owned(),
        what: format!("`{r}` removed"),
    });
    added.chain(removed).collect()
}

/// Every difference between the pinned contract `old` and the current `new` of one capability,
/// each marked breaking or compatible by the rules of behaviour 10.
pub fn differences(old: &Capability, new: &Capability) -> Vec<Difference> {
    let compare = |o: &Value, n: &Value, flow: Flow, at: &str| {
        let mut c = Comparison {
            old_root: o,
            new_root: n,
            out: Vec::new(),
        };
        c.schema(o, n, flow, at, 0);
        c.out
    };
    let mut out = compare(&old.input, &new.input, Flow::Input, "input");
    match (&old.output, &new.output) {
        (Some(o), Some(n)) => out.extend(compare(o, n, Flow::Output, "output")),
        (Some(_), None) => out.push(Difference {
            breaking: true,
            at: "output".into(),
            what: "output schema removed".into(),
        }),
        (None, Some(_)) => out.push(Difference {
            breaking: false,
            at: "output".into(),
            what: "output schema added".into(),
        }),
        (None, None) => {}
    }
    out.extend(list_difference(&old.changes, &new.changes, "changes", true));
    out.extend(list_difference(&old.reaches, &new.reaches, "reaches", true));
    out.extend(list_difference(&old.rights, &new.rights, "rights", true));
    out.extend(list_difference(&old.errors, &new.errors, "errors", false));
    if old.dry_run != new.dry_run {
        out.push(Difference {
            breaking: old.dry_run.is_some(),
            at: "dry_run".into(),
            what: format!("{:?} became {:?}", old.dry_run, new.dry_run),
        });
    }
    out
}

/// What comparing the current registry with the pinned snapshot found (behaviour 12).
#[derive(Debug, Default)]
pub struct Report {
    /// The version of each current capability by carrier ([`Capability::carrier`]): pinned, or
    /// one minor up after a compatible change, or 1.0.0 when new.
    pub versions: BTreeMap<String, Version>,
    /// The id of each current capability by carrier: the pinned one when pinned.
    pub ids: BTreeMap<String, String>,
    /// Capabilities with a breaking change, by id, with all their differences.
    pub breaking: BTreeMap<String, Vec<Difference>>,
    /// Pinned capabilities whose tool is gone.
    pub removed: Vec<String>,
    /// Capabilities not pinned yet.
    pub added: Vec<String>,
    /// Pinned capabilities that changed compatibly since.
    pub changed: Vec<String>,
    /// The aliases of each pinned capability by carrier (behaviour 18).
    pub aliases: BTreeMap<String, Vec<Alias>>,
    /// The deprecation of each pinned capability by carrier (v3 behaviour 27).
    pub deprecated: BTreeMap<String, Deprecated>,
}

impl Report {
    /// Whether the check passes: nothing removed, nothing broken.
    pub fn passes(&self) -> bool {
        self.removed.is_empty() && self.breaking.is_empty()
    }

    /// The failures, one line each, with what to do (behaviour 13).
    pub fn failures(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .removed
            .iter()
            .map(|id| {
                format!("{id}: its tool is gone; retire the id by name: scripts/capabilities.sh update --retire {id}")
            })
            .collect();
        for (id, ds) in &self.breaking {
            for d in ds.iter().filter(|d| d.breaking) {
                lines.push(format!(
                    "{id}: {}: {}: incompatible within major version; keep the change compatible or raise the major version by name: scripts/capabilities.sh update --major {id}",
                    d.at, d.what
                ));
            }
        }
        lines
    }
}

/// Compares the current capabilities with the pinned ones, matched by carrier: tool and bound
/// arguments (behaviour 12).
pub fn compare(pinned: &[Capability], current: &[Capability]) -> Report {
    let by_carrier: BTreeMap<String, &Capability> = pinned
        .iter()
        .filter(|p| !p.retired)
        .map(|p| (p.carrier(), p))
        .collect();
    // Ids, retired ids and aliases are never given to another operation (behaviour 2).
    let taken: BTreeSet<&str> = pinned
        .iter()
        .flat_map(|p| std::iter::once(p.id.as_str()).chain(p.aliases.iter().map(|a| a.id.as_str())))
        .collect();
    let mut report = Report::default();
    for c in current {
        let key = c.carrier();
        let Some(p) = by_carrier.get(&key) else {
            // A new capability whose short id is taken keeps its whole tool name (and, split,
            // the verb its own id ends with).
            let id = if taken.contains(c.id.as_str()) {
                let (domain, verb) = c.id.split_once('.').unwrap_or(("", ""));
                match c.binds.is_empty() {
                    true => format!("{domain}.{}", c.tool),
                    false => format!("{domain}.{}__{verb}", c.tool),
                }
            } else {
                c.id.clone()
            };
            report.added.push(id.clone());
            report.ids.insert(key.clone(), id);
            report.versions.insert(key, Version::FIRST);
            continue;
        };
        report.ids.insert(key.clone(), p.id.clone());
        if !p.aliases.is_empty() {
            report.aliases.insert(key.clone(), p.aliases.clone());
        }
        if let Some(d) = &p.deprecated {
            report.deprecated.insert(key.clone(), d.clone());
        }
        let ds = differences(p, c);
        let version = if ds.is_empty() {
            p.version
        } else {
            if ds.iter().any(|d| d.breaking) {
                report.breaking.insert(p.id.clone(), ds);
            } else {
                report.changed.push(p.id.clone());
            }
            p.version.minor_up()
        };
        report.versions.insert(key, version);
    }
    let carriers: BTreeSet<String> = current.iter().map(Capability::carrier).collect();
    report.removed = pinned
        .iter()
        .filter(|p| !p.retired && !carriers.contains(&p.carrier()))
        .map(|p| p.id.clone())
        .collect();
    report
}

/// The new snapshot (behaviour 13): every current capability with its pinned id and its
/// version; a breaking change only for an id named in `majors` (one major up), a removed one
/// only when named in `retire` (kept as retired). `Err` lists what is still in the way.
pub fn pin(
    pinned: &[Capability],
    current: &[Capability],
    majors: &[String],
    retire: &[String],
) -> Result<Vec<Capability>, Vec<String>> {
    let report = compare(pinned, current);
    let mut problems: Vec<String> = report
        .failures()
        .into_iter()
        .filter(|line| {
            let id = line.split(':').next().unwrap_or_default().to_owned();
            !(majors.contains(&id) && report.breaking.contains_key(&id)
                || retire.contains(&id) && report.removed.contains(&id))
        })
        .collect();
    problems.dedup();
    if !problems.is_empty() {
        return Err(problems);
    }
    let by_id: BTreeMap<&str, &Capability> = pinned.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut out: Vec<Capability> = current
        .iter()
        .map(|c| {
            let key = c.carrier();
            let id = report.ids[&key].clone();
            let version = match by_id.get(id.as_str()) {
                Some(p) if report.breaking.contains_key(&id) => p.version.major_up(),
                _ => report.versions[&key],
            };
            Capability {
                id,
                version,
                retired: false,
                aliases: report.aliases.get(&key).cloned().unwrap_or_default(),
                deprecated: report.deprecated.get(&key).cloned(),
                ..c.clone()
            }
        })
        .collect();
    out.extend(
        pinned
            .iter()
            .filter(|p| p.retired || report.removed.contains(&p.id))
            .map(|p| Capability {
                retired: true,
                ..p.clone()
            }),
    );
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

/// The snapshot with each `(old, new)` of `renames` renamed (behaviour 20): `new` must be
/// `domain.verb` and taken by no id, retired id or alias; `old` becomes an alias answered until
/// [`TRANSITION_DAYS`] after `today`. `Err` lists every rename in the way.
pub fn rename(
    snapshot: &[Capability],
    renames: &[(String, String)],
    today: crate::tickets::planning::Day,
) -> Result<Vec<Capability>, Vec<String>> {
    let mut out = snapshot.to_vec();
    let until = today.plus(TRANSITION_DAYS).to_string();
    let mut problems = Vec::new();
    for (old, new) in renames {
        let taken = out
            .iter()
            .any(|c| c.id == *new || c.aliases.iter().any(|a| a.id == *new));
        let Some(c) = out.iter_mut().find(|c| c.id == *old && !c.retired) else {
            problems.push(format!("{old}: no current capability has this id"));
            continue;
        };
        if !is_verb_id(new) {
            problems.push(format!("{old}: `{new}` is no `domain.verb` id"));
        } else if taken {
            problems.push(format!("{old}: `{new}` is taken by an id or alias"));
        } else {
            c.aliases.push(Alias {
                id: std::mem::replace(&mut c.id, new.clone()),
                until: until.clone(),
                dropped: false,
            });
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

/// The snapshot with each alias of `ids` dropped (behaviour 20): refused before its day; a dropped
/// alias stays marked so that it is never given again. `Err` lists every alias in the way.
pub fn drop_aliases(
    snapshot: &[Capability],
    ids: &[String],
    today: crate::tickets::planning::Day,
) -> Result<Vec<Capability>, Vec<String>> {
    let mut out = snapshot.to_vec();
    let mut problems = Vec::new();
    for id in ids {
        let alias = out
            .iter_mut()
            .flat_map(|c| c.aliases.iter_mut())
            .find(|a| a.id == *id && !a.dropped);
        match alias {
            None => problems.push(format!("{id}: no alias with this id")),
            Some(a) => match crate::tickets::planning::Day::parse(&a.until) {
                Some(day) if today > day => a.dropped = true,
                _ => problems.push(format!("{id}: answered until {}; not dropped", a.until)),
            },
        }
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems)
    }
}

/// The snapshot with the coarse capability of every split tool deprecated (v3 behaviour 27): a
/// current capability without bound arguments whose tool also carries capabilities with bound
/// arguments, and that is not deprecated yet, is answered until [`TRANSITION_DAYS`] after
/// `today`.
pub fn deprecate_split(
    snapshot: &[Capability],
    today: crate::tickets::planning::Day,
) -> Vec<Capability> {
    let split: BTreeSet<&str> = snapshot
        .iter()
        .filter(|c| !c.retired && !c.binds.is_empty())
        .map(|c| c.tool.as_str())
        .collect();
    let until = today.plus(TRANSITION_DAYS).to_string();
    snapshot
        .iter()
        .map(|c| {
            let mut c = c.clone();
            if !c.retired
                && c.binds.is_empty()
                && c.deprecated.is_none()
                && split.contains(c.tool.as_str())
            {
                c.deprecated = Some(Deprecated {
                    until: until.clone(),
                });
            }
            c
        })
        .collect()
}

/// The snapshot text: one capability per line, sorted by id (behaviour 12).
pub fn snapshot_text(capabilities: &[Capability]) -> String {
    let mut sorted: Vec<&Capability> = capabilities.iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    sorted
        .iter()
        .map(|c| serde_json::to_string(c).expect("a capability serializes") + "\n")
        .collect()
}

/// The capabilities of a snapshot text.
pub fn parse_snapshot(text: &str) -> Result<Vec<Capability>, String> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| serde_json::from_str(l).map_err(|e| format!("line {}: {e}", i + 1)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cap(input: Value) -> Capability {
        Capability {
            id: "workspace.read_file".into(),
            tool: "read_file".into(),
            binds: BTreeMap::new(),
            version: Version::FIRST,
            input,
            output: None,
            changes: vec![],
            reaches: vec![],
            dry_run: None,
            rights: vec![],
            errors: vec!["internal".into()],
            retired: false,
            aliases: vec![],
            deprecated: None,
        }
    }

    fn object(props: Value, required: &[&str]) -> Value {
        json!({"type": "object", "properties": props, "required": required})
    }

    fn breaking(old: Value, new: Value) -> bool {
        differences(&cap(old), &cap(new)).iter().any(|d| d.breaking)
    }

    #[test]
    fn versions_read_and_print_as_major_minor_zero() {
        let v: Version = "2.3.0".parse().unwrap();
        assert_eq!(v, Version { major: 2, minor: 3 });
        assert_eq!(v.to_string(), "2.3.0");
        assert_eq!(v.minor_up().to_string(), "2.4.0");
        assert_eq!(v.major_up().to_string(), "3.0.0");
        assert!("2.3.1".parse::<Version>().is_err());
    }

    #[test]
    fn prose_is_no_contract() {
        let old = object(
            json!({"path": {"type": "string", "description": "a"}}),
            &["path"],
        );
        let new = object(
            json!({"path": {"type": "string", "description": "b"}}),
            &["path"],
        );
        assert_eq!(without_prose(&old), without_prose(&new));
        let named = json!({"properties": {"description": {"type": "string", "title": "t"}}});
        assert_eq!(
            without_prose(&named),
            json!({"properties": {"description": {"type": "string"}}})
        );
    }

    #[test]
    fn input_may_only_widen() {
        let base = object(json!({"path": {"type": "string"}}), &["path"]);
        let two = json!({"path": {"type": "string"}, "line": {"type": "integer"}});
        assert!(!breaking(base.clone(), object(two.clone(), &["path"])));
        assert!(breaking(base.clone(), object(two, &["path", "line"])));
        assert!(breaking(base.clone(), object(json!({}), &[])));
        assert!(!breaking(
            base.clone(),
            object(json!({"path": {"type": "string"}}), &[])
        ));
        assert!(breaking(
            object(json!({"path": {"type": "string"}}), &[]),
            base
        ));
        let t = |t: Value| object(json!({"n": {"type": t}}), &[]);
        assert!(!breaking(t(json!("integer")), t(json!("number"))));
        assert!(breaking(t(json!("number")), t(json!("integer"))));
        assert!(!breaking(t(json!("string")), t(json!(["string", "null"]))));
        let e = |v: Value| object(json!({"mode": {"type": "string", "enum": v}}), &[]);
        assert!(!breaking(e(json!(["a"])), e(json!(["a", "b"]))));
        assert!(breaking(e(json!(["a", "b"])), e(json!(["a"]))));
        let m = |v: Value| object(json!({"n": {"type": "integer", "maximum": v}}), &[]);
        assert!(!breaking(m(json!(10)), m(json!(20))));
        assert!(breaking(m(json!(20)), m(json!(10))));
        let d = |v: Value| object(json!({"dry_run": {"type": "boolean", "default": v}}), &[]);
        assert!(breaking(d(json!(true)), d(json!(false))));
        // A keyword the rules do not know breaks when it changes: a person decides.
        let p = |v: &str| object(json!({"s": {"type": "string", "pattern": v}}), &[]);
        assert!(breaking(p("^a"), p("^b")));
    }

    #[test]
    fn references_and_variants_are_followed() {
        let with = |inner: Value| {
            json!({
                "type": "object",
                "properties": {"range": {"anyOf": [{"$ref": "#/$defs/Range"}, {"type": "null"}]}},
                "$defs": {"Range": inner},
            })
        };
        let start = json!({"start": {"type": "integer"}, "end": {"type": "integer"}});
        let range = object(json!({"start": {"type": "integer"}}), &["start"]);
        assert!(!breaking(
            with(range.clone()),
            with(object(start.clone(), &["start"]))
        ));
        assert!(breaking(
            with(range),
            with(object(start, &["start", "end"]))
        ));
        assert!(!breaking(
            object(json!({"x": {"type": "string"}}), &[]),
            object(
                json!({"x": {"anyOf": [{"type": "string"}, {"type": "null"}]}}),
                &[]
            ),
        ));
    }

    #[test]
    fn output_may_only_narrow() {
        let with = |o: Value| {
            let mut c = cap(json!({"type": "object"}));
            c.output = Some(o);
            c
        };
        let old = with(object(json!({"count": {"type": "integer"}}), &["count"]));
        let more = json!({"count": {"type": "integer"}, "more": {"type": "string"}});
        let broke = |new: &Capability| differences(&old, new).iter().any(|d| d.breaking);
        assert!(!broke(&with(object(more, &["count"]))));
        assert!(broke(&with(object(
            json!({"count": {"type": "integer"}}),
            &[]
        ))));
        assert!(broke(&with(object(
            json!({"count": {"type": "number"}}),
            &["count"]
        ))));
    }

    #[test]
    fn effects_and_rights_may_only_shrink() {
        let old = cap(json!({"type": "object"}));
        let mut more = old.clone();
        more.rights.push("write".into());
        more.changes.push("files".into());
        assert_eq!(
            differences(&old, &more)
                .iter()
                .filter(|d| d.breaking)
                .count(),
            2
        );
        assert!(!differences(&more, &old).iter().any(|d| d.breaking));
        let mut errors = old.clone();
        errors.errors.push("not_granted".into());
        assert!(!differences(&old, &errors).iter().any(|d| d.breaking));
        let mut dry = old.clone();
        dry.dry_run = Some(DryRun {
            argument: "dry_run".into(),
            by_default: true,
        });
        assert!(!differences(&old, &dry).iter().any(|d| d.breaking));
        assert!(differences(&dry, &old).iter().any(|d| d.breaking));
    }

    #[test]
    fn compare_and_pin_version_the_snapshot() {
        let pinned = vec![cap(object(json!({"path": {"type": "string"}}), &["path"]))];
        assert_eq!(
            compare(&pinned, &pinned).versions["read_file"],
            Version::FIRST
        );
        let two = json!({"path": {"type": "string"}, "line": {"type": "integer"}});
        let mut compatible = cap(object(two, &["path"]));
        compatible.id = "code.read_file".into(); // a regenerated id never replaces the pinned one
        let mut new_tool = cap(json!({"type": "object"}));
        new_tool.tool = "list_files".into();
        new_tool.id = "workspace.list_files".into();
        let now = [compatible.clone(), new_tool];
        let report = compare(&pinned, &now);
        assert!(report.passes());
        assert_eq!(report.versions["read_file"].to_string(), "1.1.0");
        assert_eq!(report.ids["read_file"], "workspace.read_file");
        assert_eq!(report.added, vec!["workspace.list_files"]);
        let snapshot = pin(&pinned, &now, &[], &[]).unwrap();
        assert_eq!(snapshot[1].id, "workspace.read_file");
        assert_eq!(snapshot[1].version.to_string(), "1.1.0");
        assert_eq!(parse_snapshot(&snapshot_text(&snapshot)).unwrap(), snapshot);
        assert!(compare(&snapshot, &now).changed.is_empty());

        let broken = [cap(object(json!({}), &[]))];
        let report = compare(&pinned, &broken);
        assert!(!report.passes());
        assert!(report.failures()[0].contains("--major workspace.read_file"));
        assert!(pin(&pinned, &broken, &[], &[]).is_err());
        let raised = pin(&pinned, &broken, &["workspace.read_file".into()], &[]).unwrap();
        assert_eq!(raised[0].version.to_string(), "2.0.0");
        assert!(compare(&raised, &broken).passes());

        assert_eq!(compare(&pinned, &[]).removed, vec!["workspace.read_file"]);
        assert!(pin(&pinned, &[], &[], &[]).is_err());
        let retired = pin(&pinned, &[], &[], &["workspace.read_file".into()]).unwrap();
        assert!(retired[0].retired);
        assert!(compare(&retired, &[]).passes());
    }

    /// SPEC-0361 v2 AK-11: a rename keeps the old id as an alias for the transition period, a
    /// taken or malformed id is refused, an alias is dropped only after its day and never given
    /// again; pinning keeps the aliases.
    #[test]
    fn renames_keep_the_old_id_as_an_alias() {
        use crate::tickets::planning::Day;
        let today = Day::parse("2026-12-09").unwrap();
        let mut git = cap(json!({"type": "object"}));
        git.id = "git.git_status".into();
        git.tool = "git_status".into();
        let mut taken = cap(json!({"type": "object"}));
        taken.id = "git.log".into();
        taken.tool = "git_log".into();
        let snapshot = vec![git.clone(), taken];
        let r = |old: &str, new: &str| vec![(old.to_owned(), new.to_owned())];
        let renamed = rename(&snapshot, &r("git.git_status", "git.status"), today).unwrap();
        let status = renamed.iter().find(|c| c.tool == "git_status").unwrap();
        assert_eq!(status.id, "git.status");
        assert_eq!(status.aliases[0].id, "git.git_status");
        assert_eq!(status.aliases[0].until, "2027-06-07");
        assert_eq!(parse_snapshot(&snapshot_text(&renamed)).unwrap(), renamed);
        // Taken by an id, by an alias, malformed, or no such id.
        assert!(rename(&snapshot, &r("git.git_status", "git.log"), today).is_err());
        assert!(rename(&renamed, &r("git.status", "git.git_status"), today).is_err());
        assert!(rename(&snapshot, &r("git.git_status", "Git.Status"), today).is_err());
        assert!(rename(&snapshot, &r("git.nope", "git.nope2"), today).is_err());
        // Pinning keeps the aliases and the renamed id; a new tool whose short id is an alias
        // keeps its whole name.
        let mut current = git.clone();
        current.id = "git.whatever".into();
        let mut clash = cap(json!({"type": "object"}));
        clash.tool = "git_git_status".into();
        clash.id = "git.git_status".into();
        let report = compare(&renamed, &[current.clone(), clash.clone()]);
        assert_eq!(report.ids["git_git_status"], "git.git_git_status");
        let pinned = pin(&renamed, &[current], &[], &["git.log".into()]).unwrap();
        let status = pinned.iter().find(|c| c.tool == "git_status").unwrap();
        assert_eq!(
            (status.id.as_str(), status.aliases.len()),
            ("git.status", 1)
        );
        // Dropping: refused on its day, done after it, never answered or given again.
        let drop = |day: &str| {
            drop_aliases(
                &pinned,
                &["git.git_status".into()],
                Day::parse(day).unwrap(),
            )
        };
        assert!(drop("2027-06-07").is_err());
        let dropped = drop("2027-06-08").unwrap();
        let status = dropped.iter().find(|c| c.tool == "git_status").unwrap();
        assert!(status.aliases[0].dropped && status.live_aliases().next().is_none());
        assert!(rename(&dropped, &r("git.status", "git.git_status"), today).is_err());
        assert!(is_verb_id("ui.settings") && !is_verb_id("ui") && !is_verb_id("a.b.c"));
    }

    /// SPEC-0361 v3 AK-14, AK-16: the values of a split tool are matched by tool and bound
    /// arguments, its coarse capability is deprecated once at the pinning, and pinning keeps it.
    #[test]
    fn split_values_are_matched_by_their_binds() {
        use crate::tickets::planning::Day;
        let coarse = |id: &str| {
            let mut c = cap(json!({"type": "object"}));
            c.id = id.into();
            c.tool = "git_stash".into();
            c
        };
        let value = |id: &str, action: &str| {
            let mut c = coarse(id);
            c.binds.insert("action".into(), json!(action));
            c
        };
        assert_eq!(
            value("git.stash_push", "push").carrier(),
            r#"git_stash{"action":"push"}"#
        );
        assert_eq!(coarse("git.stash").carrier(), "git_stash");
        let pinned = vec![coarse("git.stash")];
        let now = vec![
            coarse("git.stash"),
            value("git.stash_push", "push"),
            value("git.stash_pop", "pop"),
        ];
        let report = compare(&pinned, &now);
        assert!(report.passes());
        assert_eq!(report.added, vec!["git.stash_push", "git.stash_pop"]);
        let snapshot = pin(&pinned, &now, &[], &[]).unwrap();
        let today = Day::parse("2026-12-09").unwrap();
        let deprecated = deprecate_split(&snapshot, today);
        let stash = deprecated.iter().find(|c| c.id == "git.stash").unwrap();
        assert_eq!(stash.deprecated.as_ref().unwrap().until, "2027-06-07");
        assert!(deprecated.iter().filter(|c| c.deprecated.is_some()).count() == 1);
        assert_eq!(
            parse_snapshot(&snapshot_text(&deprecated)).unwrap(),
            deprecated
        );
        // Kept through the next pinning, never moved to a later day.
        let again = pin(&deprecated, &now, &[], &[]).unwrap();
        let later = deprecate_split(&again, Day::parse("2027-01-01").unwrap());
        let stash = later.iter().find(|c| c.id == "git.stash").unwrap();
        assert_eq!(stash.deprecated.as_ref().unwrap().until, "2027-06-07");
        // A value whose id is taken keeps the whole tool name with its verb; a value gone is
        // removed like a tool.
        let mut clash = value("git.stash", "list");
        clash.id = "git.stash".into();
        assert_eq!(
            compare(&pinned, &[clash]).ids[r#"git_stash{"action":"list"}"#],
            "git.git_stash__stash"
        );
        assert_eq!(
            compare(&again, &pinned).removed,
            vec!["git.stash_pop", "git.stash_push"]
        );
    }
}
