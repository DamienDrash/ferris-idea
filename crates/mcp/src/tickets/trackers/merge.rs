//! The comparison of a linked item with its issue (`SPEC-0380` behaviours 13, 16, 17): three
//! values per field — the base both sides last agreed on, the local and the remote one — decide
//! whether the local item takes the remote value, the local value goes out, or the field is a
//! conflict that waits for someone's choice. Labels merge as a set and never conflict.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ferris_idea_core::tickets::State;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The state of an issue, and the local state seen through it (behaviour 13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Open: every open local state.
    Open,
    /// Closed as done.
    Completed,
    /// Closed as not planned: `cancelled` and `failed`.
    NotPlanned,
}

impl Status {
    /// How a local state looks from the tracker (behaviour 13).
    pub fn of(state: State) -> Status {
        match state {
            State::Done => Status::Completed,
            State::Cancelled | State::Failed => Status::NotPlanned,
            _ => Status::Open,
        }
    }

    /// The local state an item in `current` goes to for `self` (behaviour 13).
    pub fn target(self, current: State) -> State {
        match self {
            Status::Completed => State::Done,
            Status::NotPlanned => State::Cancelled,
            Status::Open => match current {
                State::Done | State::Failed => State::Ready,
                State::Cancelled => State::Proposed,
                other => other,
            },
        }
    }

    /// The name in answers.
    pub fn name(self) -> &'static str {
        match self {
            Status::Open => "open",
            Status::Completed => "completed",
            Status::NotPlanned => "not_planned",
        }
    }
}

/// The shortest legal path of states from `from` to `to` without `assigned` (which needs an
/// assignee), `from` left out; `None` when the transition table allows none (behaviour 13).
pub fn path(from: State, to: State) -> Option<Vec<State>> {
    if from == to {
        return Some(Vec::new());
    }
    let mut came: BTreeMap<State, State> = BTreeMap::new();
    let mut queue = VecDeque::from([from]);
    while let Some(s) = queue.pop_front() {
        for &n in s.next() {
            if n == State::Assigned || n == from || came.contains_key(&n) {
                continue;
            }
            came.insert(n, s);
            if n == to {
                let mut out = vec![to];
                let mut at = to;
                while let Some(&p) = came.get(&at) {
                    if p == from {
                        break;
                    }
                    out.push(p);
                    at = p;
                }
                out.reverse();
                return Some(out);
            }
            queue.push_back(n);
        }
    }
    None
}

/// The synced fields of one side, in local form (behaviour 14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fields {
    /// The title.
    pub title: String,
    /// The description (the issue's body).
    pub description: String,
    /// The state.
    pub status: Status,
    /// The labels valid in the store.
    pub labels: BTreeSet<String>,
}

/// The fields that conflict, by name (behaviour 17).
pub const SCALARS: [&str; 3] = ["title", "description", "state"];

impl Fields {
    /// The value of the scalar field `name`.
    pub fn get(&self, name: &str) -> Value {
        match name {
            "title" => json!(self.title),
            "description" => json!(self.description),
            _ => json!(self.status.name()),
        }
    }

    /// Sets the scalar field `name` to the one of `from`.
    pub fn take(&mut self, name: &str, from: &Fields) {
        match name {
            "title" => self.title.clone_from(&from.title),
            "description" => self.description.clone_from(&from.description),
            _ => self.status = from.status,
        }
    }
}

/// A conflict kept in the sync state until someone resolves it (behaviour 17).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conflict {
    /// The local value.
    pub local: Value,
    /// The remote value.
    pub remote: Value,
    /// `local` or `remote`: the side that changed last.
    pub newer: String,
}

/// What one comparison decides (behaviour 16).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    /// Scalar fields the local item takes from the remote side.
    pub to_local: Vec<&'static str>,
    /// Labels to add to the local item.
    pub add_labels: BTreeSet<String>,
    /// Labels to remove from the local item.
    pub remove_labels: BTreeSet<String>,
    /// Scalar fields that go out (or stay local without write-back).
    pub outgoing: Vec<&'static str>,
    /// The labels the issue should have, when they go out.
    pub outgoing_labels: Option<BTreeSet<String>>,
    /// New conflicts by field.
    pub conflicts: BTreeMap<&'static str, Conflict>,
}

impl Outcome {
    /// Whether the local item changes.
    pub fn changes_local(&self) -> bool {
        !self.to_local.is_empty() || !self.add_labels.is_empty() || !self.remove_labels.is_empty()
    }
}

/// Compares `local` and `remote` with `base` (none after a lost sync state); fields in `held`
/// are open conflicts and left alone. `local_newer` says per field whether the local side changed
/// after the remote one, for [`Conflict::newer`] (behaviours 16, 17).
pub fn compare(
    base: Option<&Fields>,
    local: &Fields,
    remote: &Fields,
    held: &BTreeSet<String>,
    local_newer: impl Fn(&str) -> bool,
) -> Outcome {
    let mut out = Outcome::default();
    for name in SCALARS {
        if held.contains(name) {
            continue;
        }
        let (l, r) = (local.get(name), remote.get(name));
        if l == r {
            continue;
        }
        match base.map(|b| b.get(name)) {
            Some(b) if b == l => out.to_local.push(name),
            Some(b) if b == r => out.outgoing.push(name),
            _ => {
                let newer = if local_newer(name) { "local" } else { "remote" };
                out.conflicts.insert(
                    name,
                    Conflict {
                        local: l,
                        remote: r,
                        newer: newer.into(),
                    },
                );
            }
        }
    }
    let merged: BTreeSet<String> = match base {
        // Without a base nothing is known to be removed: the union.
        None => local.labels.union(&remote.labels).cloned().collect(),
        Some(b) => {
            let removed: BTreeSet<&String> = b
                .labels
                .iter()
                .filter(|l| !local.labels.contains(*l) || !remote.labels.contains(*l))
                .collect();
            local
                .labels
                .iter()
                .chain(&remote.labels)
                .filter(|l| !removed.contains(l))
                .cloned()
                .collect()
        }
    };
    out.add_labels = merged.difference(&local.labels).cloned().collect();
    out.remove_labels = local.labels.difference(&merged).cloned().collect();
    if merged != remote.labels {
        out.outgoing_labels = Some(merged);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(title: &str, status: Status, labels: &[&str]) -> Fields {
        Fields {
            title: title.into(),
            description: "body".into(),
            status,
            labels: labels.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    /// SPEC-0380 AK-4: the shortest legal steps, never through `assigned`.
    #[test]
    fn states_change_along_legal_steps() {
        use State::*;
        assert_eq!(
            path(Proposed, Done),
            Some(vec![Ready, InProgress, InReview, Done])
        );
        assert_eq!(path(Ready, Cancelled), Some(vec![Cancelled]));
        assert_eq!(path(Done, Ready), Some(vec![Ready]));
        assert_eq!(path(Blocked, Blocked), Some(vec![]));
        assert_eq!(Status::Open.target(Done), Ready);
        assert_eq!(Status::Open.target(Cancelled), Proposed);
        assert_eq!(Status::Open.target(InReview), InReview);
        assert_eq!(Status::NotPlanned.target(Failed), Cancelled);
        assert_eq!(Status::of(Failed), Status::NotPlanned);
        for from in State::ALL {
            for to in [Done, Cancelled, Ready, Proposed] {
                let p = path(*from, to).unwrap_or_else(|| panic!("{from} to {to}"));
                let mut at = *from;
                for s in &p {
                    assert!(at.may_go_to(*s), "{at} to {s}");
                    at = *s;
                }
                assert_eq!(at, to);
            }
        }
    }

    /// SPEC-0380 AK-4, AK-5: remote-only, local-only, equal and conflicting changes; labels.
    #[test]
    fn three_values_decide_each_field() {
        let base = fields("A", Status::Open, &["ui", "old"]);
        let none = BTreeSet::new();
        // Remote changed the title and closed; local added a label and removed one.
        let local = fields("A", Status::Open, &["ui", "mine"]);
        let remote = fields("B", Status::Completed, &["ui", "old", "theirs"]);
        let o = compare(Some(&base), &local, &remote, &none, |_| false);
        assert_eq!(o.to_local, vec!["title", "state"]);
        assert!(o.outgoing.is_empty() && o.conflicts.is_empty());
        assert_eq!(o.add_labels, BTreeSet::from(["theirs".to_owned()]));
        assert!(o.remove_labels.is_empty());
        assert_eq!(
            o.outgoing_labels,
            Some(
                ["mine", "theirs", "ui"]
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect()
            )
        );
        // Local changed the title: outgoing; both changed the state differently: a conflict.
        let local = fields("C", Status::NotPlanned, &["ui", "old"]);
        let remote = fields("A", Status::Completed, &["ui", "old"]);
        let o = compare(Some(&base), &local, &remote, &none, |f| f == "state");
        assert_eq!(o.outgoing, vec!["title"]);
        let c = &o.conflicts["state"];
        assert_eq!(
            (c.local.clone(), c.remote.clone()),
            (json!("not_planned"), json!("completed"))
        );
        assert_eq!(c.newer, "local");
        assert!(!o.changes_local() && o.outgoing_labels.is_none());
        // A held conflict is left alone; equal values need nothing.
        let held = BTreeSet::from(["state".to_owned()]);
        let o = compare(Some(&base), &local, &remote, &held, |_| false);
        assert!(o.conflicts.is_empty());
        let o = compare(Some(&base), &local, &local, &none, |_| false);
        assert_eq!(o, Outcome::default());
        // Without a base every difference is a conflict and labels are the union.
        let o = compare(None, &local, &remote, &none, |_| false);
        assert_eq!(o.conflicts.len(), 2);
        assert_eq!(o.conflicts["title"].newer, "remote");
        assert!(o.add_labels.is_empty() && o.outgoing_labels.is_none());
    }
}
