//! Memory entries as nodes of the knowledge graph (`SPEC-0343` v5 behaviour 13a, `SPEC-0372`
//! behaviour 27, ROADMAP M14.7): every entry of the task and project layers of this workspace is a
//! `memory` node written by the entry's author; a node whose entry is gone ends. Session entries
//! and the user layer never become nodes.

use std::collections::{BTreeMap, BTreeSet};

use super::{Author, Entry, Layer, Trust};
use crate::knowledge::{Actor, ActorKind, Fact, KnowledgeStore, Level, NodeKind, Writer};

/// Longest label, as the graph allows it.
const MAX_LABEL: usize = 200;

/// What a sync did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Synced {
    /// Ids of the nodes added.
    pub added: Vec<String>,
    /// Ids of the nodes that got their next version.
    pub changed: Vec<String>,
    /// Ids of the nodes ended because their entry is gone.
    pub ended: Vec<String>,
    /// Nodes left as they are: someone changed them in the graph, or retracted them.
    pub kept: Vec<String>,
    /// Entries the graph refused, and what it decided on its own.
    pub notes: Vec<String>,
}

impl Synced {
    /// Whether the graph changed, so it needs saving.
    pub fn wrote(&self) -> bool {
        !(self.added.is_empty() && self.changed.is_empty() && self.ended.is_empty())
    }
}

/// The node key of an entry, `<layer>/m<k>`; `None` for the session and user layers.
pub fn node_key(e: &Entry) -> Option<String> {
    matches!(e.layer, Layer::Task | Layer::Project | Layer::Team)
        .then(|| format!("{}/{}", e.layer.name(), e.id))
}

fn source(id: &str) -> String {
    format!("memory:{id}")
}

/// The entry's author as the graph's actor (SPEC-0372 behaviour 27).
fn author(e: &Entry) -> Actor {
    match e.by {
        // Anyone of the team may have written it, so it is not the person's (v9 behaviour 29).
        Author::User if e.by_team() => Actor {
            kind: ActorKind::Tool,
            name: Some("team memory".into()),
            version: None,
        },
        Author::User => Actor::person(),
        Author::Agent => Actor {
            kind: ActorKind::Agent,
            name: Some(
                e.agent
                    .as_deref()
                    .unwrap_or("an unnamed agent")
                    .chars()
                    .take(crate::knowledge::model::MAX_ACTOR)
                    .collect(),
            ),
            version: None,
        },
    }
}

fn fact(e: &Entry) -> Fact {
    let first = e.text.lines().map(str::trim).find(|l| !l.is_empty());
    let label: String = first.unwrap_or(&e.id).chars().take(MAX_LABEL).collect();
    let mut properties = BTreeMap::from([("kind".to_owned(), e.kind.name().to_owned())]);
    if let Some(t) = &e.task {
        properties.insert("task".into(), t.clone());
    }
    Fact {
        label: Some(label),
        text: Some(e.text.clone()),
        properties,
        source: source(&e.id),
        revision: None,
        valid_from: Some(e.created),
        valid_until: e.valid_until,
        level: Some(match e.trust {
            Trust::User => Level::Confirmed,
            // Another member's word is not the person's until they confirm the node (v7
            // behaviour 29).
            Trust::Team | Trust::Agent => Level::Inferred,
            Trust::Untrusted => Level::Untrusted,
        }),
        basis: format!(
            "memory entry {} ({}, {})",
            e.id,
            e.layer.name(),
            e.kind.name()
        ),
        evidence: Vec::new(),
    }
}

/// Brings the `memory` nodes of `graph` in line with `entries`, this workspace's entries
/// (behaviour 13a): each task and project entry's node is added or gets its next version as
/// written by the entry's author; a node of the memory whose entry is gone ends at `ending.now`,
/// written by the tool `ending`.
pub fn sync(
    graph: &mut KnowledgeStore,
    entries: &[&Entry],
    workspace_trusted: bool,
    ending: &Writer,
) -> Synced {
    sync_from(graph, entries, true, workspace_trusted, ending)
}

/// [`sync`] from a memory file that may be `complete` or not: when an entry of it has a problem
/// and is left out, no node is ended, since a node whose entry is missing cannot be told from one
/// whose entry was deleted (`SPEC-0343` v6 behaviour 13a).
pub fn sync_from(
    graph: &mut KnowledgeStore,
    entries: &[&Entry],
    complete: bool,
    workspace_trusted: bool,
    ending: &Writer,
) -> Synced {
    let mut r = Synced::default();
    let mut held = BTreeSet::new();
    for e in entries {
        let Some(key) = node_key(e) else { continue };
        held.insert(key.clone());
        let writer = Writer {
            actor: author(e),
            workspace_trusted,
            now: ending.now,
            has_secret: ending.has_secret,
        };
        let f = fact(e);
        let current = graph
            .find(NodeKind::Memory, &key)
            .map(|n| (n.id.clone(), n.current.clone()));
        let written = match current {
            Some((id, cur)) if cur.provenance.source != f.source => {
                r.kept.push(id);
                continue;
            }
            // The person confirmed what the team's entry still says (v9 behaviour 29).
            Some((_, cur))
                if e.layer == Layer::Team
                    && workspace_trusted
                    && cur.trust.level == Level::Confirmed
                    && cur.retracted.is_none()
                    && cur.text == f.text
                    && cur.validity.until == f.valid_until =>
            {
                continue;
            }
            Some((id, _)) => graph.change(&id, f, &writer).map(|o| {
                if !o.unchanged {
                    r.changed.push(o.id);
                }
                o.notes
            }),
            None if graph
                .nodes()
                .any(|n| n.kind == NodeKind::Memory && n.key == key) =>
            {
                r.kept.push(format!("{key} (retracted)"));
                continue;
            }
            None => graph.add_node(NodeKind::Memory, &key, f, &writer).map(|o| {
                r.added.push(o.id);
                o.notes
            }),
        };
        match written {
            Ok(notes) => r.notes.extend(notes),
            Err(why) => r
                .notes
                .push(format!("memory entry {} left out: {why}", e.id)),
        }
    }
    if !complete {
        r.notes.push(
            "no memory node was ended: the memory file has a problem, so a missing entry may not be deleted"
                .into(),
        );
        return r;
    }
    let gone: Vec<_> = graph
        .nodes()
        .filter(|n| n.kind == NodeKind::Memory && !held.contains(&n.key))
        .filter(|n| n.current.retracted.is_none() && n.current.validity.until.is_none())
        .filter(|n| n.current.provenance.source.starts_with("memory:"))
        .map(|n| (n.id.clone(), n.current.clone()))
        .collect();
    for (id, s) in gone {
        let f = Fact {
            label: s.label,
            text: s.text,
            properties: s.properties,
            source: s.provenance.source.clone(),
            revision: s.provenance.revision,
            valid_from: None,
            valid_until: Some(ending.now.max(s.validity.from + 1)),
            level: Some(s.trust.level.min(Level::Inferred)),
            basis: format!(
                "the memory entry {} was deleted",
                s.provenance.source.trim_start_matches("memory:")
            ),
            evidence: Vec::new(),
        };
        match graph.change(&id, f, ending) {
            Ok(o) => {
                r.ended.push(id);
                r.notes.extend(o.notes);
            }
            Err(why) => r.notes.push(format!("{id} not ended: {why}")),
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Kind;

    #[test]
    fn an_entry_becomes_a_node_fact() {
        let e = Entry {
            id: "m7".into(),
            layer: Layer::Task,
            kind: Kind::Handoff,
            text: "\n  Next: run the gate\nthen land".into(),
            tags: vec!["ci".into()],
            task: Some("T-1".into()),
            workspace: Some("/w".into()),
            by: Author::Agent,
            agent: Some("claude-code 2.0".into()),
            source: None,
            trust: Trust::Agent,
            created: 100,
            updated: 200,
            valid_until: Some(900),
        };
        assert_eq!(node_key(&e).as_deref(), Some("task/m7"));
        let f = fact(&e);
        assert_eq!(f.label.as_deref(), Some("Next: run the gate"));
        assert_eq!((f.valid_from, f.valid_until), (Some(100), Some(900)));
        assert_eq!(f.level, Some(Level::Inferred));
        assert_eq!(f.basis, "memory entry m7 (task, handoff)");
        assert_eq!(f.properties["task"], "T-1");
        assert_eq!(author(&e).name.as_deref(), Some("claude-code 2.0"));
        for layer in [Layer::Session, Layer::User] {
            assert_eq!(node_key(&Entry { layer, ..e.clone() }), None);
        }
    }
}
