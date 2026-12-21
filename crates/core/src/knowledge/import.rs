//! The import of an analysis's batch into the graph and the first analysis imported, the project
//! model (`SPEC-0372` behaviours 26–26f, ROADMAP M14.2). An import changes and ends only the
//! records its own tool wrote from its own source; what a person, an agent, another tool or
//! another source wrote is kept.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};

use super::model::{ActorKind, EdgeKind, Level, NodeKind, State, is_url};
use super::store::{Fact, KnowledgeStore, MAX_NODES, Writer};
use crate::project::ProjectModel;

/// A node of a batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportNode {
    /// Its kind.
    pub kind: NodeKind,
    /// Its key.
    pub key: String,
    /// Its label.
    pub label: String,
    /// Its text.
    pub text: Option<String>,
    /// Its properties.
    pub properties: BTreeMap<String, String>,
    /// What it rests on.
    pub evidence: Vec<String>,
}

/// An edge of a batch, its end nodes by kind and key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportEdge {
    /// Its kind.
    pub kind: EdgeKind,
    /// The start node.
    pub from: (NodeKind, String),
    /// The end node.
    pub to: (NodeKind, String),
    /// Its properties.
    pub properties: BTreeMap<String, String>,
    /// What it rests on.
    pub evidence: Vec<String>,
}

/// What one analysis found (behaviour 26a).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Batch {
    /// The analysis output it came from; not a URL.
    pub source: String,
    /// The commit or schema version it was taken from.
    pub revision: String,
    /// Why its records hold.
    pub basis: String,
    /// Its nodes.
    pub nodes: Vec<ImportNode>,
    /// Its edges.
    pub edges: Vec<ImportEdge>,
    /// A history: what it no longer holds is not ended (behaviour 26g).
    pub additive: bool,
}

/// What an import did (behaviour 26e).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Ids of the records added.
    pub added: Vec<String>,
    /// Ids of the records that got their next version.
    pub changed: Vec<String>,
    /// Records that wrote nothing.
    pub unchanged: usize,
    /// Ids of the records ended.
    pub ended: Vec<String>,
    /// Records someone else wrote or retracted, by id or kind and key.
    pub kept: Vec<String>,
    /// Records left out and what the store decided on its own.
    pub notes: Vec<String>,
}

impl KnowledgeStore {
    /// Imports `batch` as the tool `writer` (behaviours 26–26e): all of it, or nothing when the
    /// store refuses to write.
    pub fn import(&mut self, batch: &Batch, writer: &Writer) -> Result<ImportReport, String> {
        self.writable()?;
        if writer.actor.kind != ActorKind::Tool {
            return Err("only a tool imports a batch".into());
        }
        if is_url(&batch.source) {
            return Err("an import's source is an analysis, not a URL".into());
        }
        let mut nodes = BTreeSet::new();
        if let Some(n) = batch.nodes.iter().find(|n| !nodes.insert((n.kind, &n.key))) {
            return Err(format!("the batch holds a {} node twice", n.kind.name()));
        }
        let mut edges = BTreeSet::new();
        if let Some(e) = batch
            .edges
            .iter()
            .find(|e| !edges.insert((e.kind, &e.from, &e.to)))
        {
            return Err(format!("the batch holds a {} edge twice", e.kind.name()));
        }
        // A batch that would take the graph over its bound is refused whole, never cut short
        // (behaviour 26i).
        let new = batch
            .nodes
            .iter()
            .filter(|n| self.find(n.kind, &n.key).is_none())
            .count();
        let held = self.nodes().count();
        if held + new > MAX_NODES {
            return Err(format!(
                "the import needs {new} new nodes beside the {held} held, and a workspace holds at most {MAX_NODES}: nothing was imported"
            ));
        }
        Ok(self.import_into(batch, writer))
    }

    fn import_into(&mut self, batch: &Batch, writer: &Writer) -> ImportReport {
        let mut r = ImportReport::default();
        let mut held = BTreeSet::new();
        let ours = |s: &State| {
            s.provenance.actor.kind == ActorKind::Tool
                && s.provenance.actor.name == writer.actor.name
                && s.provenance.source == batch.source
        };
        let shown = |kind: &str, key: &str| {
            if (writer.has_secret)(key) {
                format!("{kind} (key withheld)")
            } else {
                format!("{kind} {key}")
            }
        };
        let fact = |label: Option<&String>,
                    text: Option<String>,
                    properties: &BTreeMap<String, String>,
                    evidence: &[String]| Fact {
            label: label.cloned(),
            text,
            properties: properties.clone(),
            source: batch.source.clone(),
            revision: Some(batch.revision.clone()),
            level: Some(Level::Checked),
            basis: batch.basis.clone(),
            evidence: evidence.to_vec(),
            ..Fact::default()
        };
        for n in &batch.nodes {
            let what = shown(n.kind.name(), &n.key);
            let f = fact(Some(&n.label), n.text.clone(), &n.properties, &n.evidence);
            let current = self
                .find(n.kind, &n.key)
                .map(|x| (x.id.clone(), x.current.clone()));
            let refused = retracted_by_others(self.nodes_with(n.kind, &n.key).map(|x| &x.current));
            let written = match current {
                Some((id, cur)) => {
                    held.insert(id.clone());
                    self.settle_own(&id, &cur, f, writer, ours(&cur), &mut r)
                }
                None if refused => {
                    r.kept.push(format!("{what} (retracted)"));
                    Ok(())
                }
                None => self.add_node(n.kind, &n.key, f, writer).map(|o| {
                    held.insert(o.id.clone());
                    r.added.push(o.id);
                    r.notes.extend(o.notes);
                }),
            };
            if let Err(why) = written {
                r.notes.push(format!("{what} left out: {why}"));
            }
        }
        for e in &batch.edges {
            let what = format!(
                "{} {} → {}",
                e.kind.name(),
                shown(e.from.0.name(), &e.from.1),
                shown(e.to.0.name(), &e.to.1)
            );
            let ends = (self.find(e.from.0, &e.from.1), self.find(e.to.0, &e.to.1));
            let (Some(from), Some(to)) =
                (ends.0.map(|x| x.id.clone()), ends.1.map(|x| x.id.clone()))
            else {
                r.notes.push(format!(
                    "{what} left out: an end node is missing or retracted"
                ));
                continue;
            };
            let live = (self.edges_joining(e.kind, &from, &to))
                .find(|x| x.current.retracted.is_none() && x.current.validity.until.is_none())
                .map(|x| (x.id.clone(), x.current.clone()));
            let refused =
                retracted_by_others(self.edges_joining(e.kind, &from, &to).map(|x| &x.current));
            let f = fact(None, None, &e.properties, &e.evidence);
            let written = match live {
                Some((id, cur)) => {
                    held.insert(id.clone());
                    self.settle_own(&id, &cur, f, writer, ours(&cur), &mut r)
                }
                None if refused => {
                    r.kept.push(format!("{what} (retracted)"));
                    Ok(())
                }
                None => self.add_edge(e.kind, &from, &to, f, writer).map(|o| {
                    held.insert(o.id.clone());
                    r.added.push(o.id);
                    r.notes.extend(o.notes);
                }),
            };
            if let Err(why) = written {
                r.notes.push(format!("{what} left out: {why}"));
            }
        }
        let open = |s: &State| {
            !batch.additive && ours(s) && s.retracted.is_none() && s.validity.until.is_none()
        };
        let ending: Vec<(String, State)> = (self.nodes().map(|n| (&n.id, &n.current)))
            .chain(self.edges().map(|e| (&e.id, &e.current)))
            .filter(|(id, s)| open(s) && !held.contains(*id))
            .map(|(id, s)| (id.clone(), s.clone()))
            .collect();
        for (id, s) in ending {
            let f = Fact {
                label: s.label,
                text: s.text,
                properties: s.properties,
                source: s.provenance.source,
                revision: s.provenance.revision,
                valid_from: None,
                valid_until: Some(writer.now.max(s.validity.from + 1)),
                level: Some(s.trust.level),
                basis: s.trust.basis,
                evidence: s.trust.evidence,
            };
            match self.change(&id, f, writer) {
                Ok(_) => r.ended.push(id),
                Err(why) => r.notes.push(format!("{id} not ended: {why}")),
            }
        }
        r
    }

    /// Writes `f` over the batch's record `id` when it is the import's own and changed
    /// (behaviours 26b, 26c).
    fn settle_own(
        &mut self,
        id: &str,
        cur: &State,
        mut f: Fact,
        writer: &Writer,
        own: bool,
        r: &mut ImportReport,
    ) -> Result<(), String> {
        if !own {
            r.kept.push(id.to_owned());
            return Ok(());
        }
        let level = if writer.workspace_trusted {
            Level::Checked
        } else {
            Level::Untrusted
        };
        let same = cur.label == f.label
            && cur.text == f.text
            && cur.properties == f.properties
            && cur.trust.basis == f.basis
            && cur.trust.evidence == f.evidence
            && cur.trust.level == level
            && cur.validity.until.is_none();
        if same {
            r.unchanged += 1;
            return Ok(());
        }
        if cur.validity.until.is_some() {
            f.valid_from = Some(writer.now);
        }
        let o = self.change(id, f, writer)?;
        r.changed.push(o.id);
        r.notes.extend(o.notes);
        Ok(())
    }
}

/// Whether the newest of these versions was retracted by the person or an agent (behaviour 26b).
fn retracted_by_others<'a>(states: impl Iterator<Item = &'a State>) -> bool {
    states
        .last()
        .and_then(|s| s.retracted.as_ref())
        .is_some_and(|x| x.by.kind != ActorKind::Tool)
}

/// The project model as a batch (behaviour 26f).
pub fn project_model_batch(model: &ProjectModel) -> Batch {
    let json = serde_json::to_vec(model).unwrap_or_default();
    let digest: String = Sha256::digest(&json)
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut nodes: BTreeMap<(NodeKind, String), ImportNode> = BTreeMap::new();
    let mut edges: BTreeMap<(EdgeKind, String, String), ImportEdge> = BTreeMap::new();
    for m in &model.modules {
        let tool = m.kind.tool_name();
        let key = format!("{}:{}", tool.to_lowercase(), m.dir);
        let evidence = vec![format!("{tool} build file in {}", m.dir)];
        let mut properties = BTreeMap::from([
            ("build_tool".to_owned(), tool.to_owned()),
            ("dir".to_owned(), m.dir.clone()),
        ]);
        for (name, value) in [("version", &m.version), ("toolchain", &m.toolchain)] {
            if let Some(v) = value {
                properties.insert(name.into(), v.clone());
            }
        }
        nodes
            .entry((NodeKind::Module, key.clone()))
            .or_insert(ImportNode {
                kind: NodeKind::Module,
                key: key.clone(),
                label: m.name.clone(),
                text: None,
                properties,
                evidence: evidence.clone(),
            });
        for d in &m.dependencies {
            let dep = format!("{}:{}", tool.to_lowercase(), d.name);
            nodes
                .entry((NodeKind::Dependency, dep.clone()))
                .or_insert(ImportNode {
                    kind: NodeKind::Dependency,
                    key: dep.clone(),
                    label: d.name.clone(),
                    text: None,
                    properties: BTreeMap::from([("build_tool".to_owned(), tool.to_owned())]),
                    evidence: evidence.clone(),
                });
            let edge = edges
                .entry((EdgeKind::DependsOn, key.clone(), dep.clone()))
                .or_insert(ImportEdge {
                    kind: EdgeKind::DependsOn,
                    from: (NodeKind::Module, key.clone()),
                    to: (NodeKind::Dependency, dep),
                    properties: BTreeMap::from([
                        ("requirement".to_owned(), d.requirement.clone()),
                        ("scope".to_owned(), String::new()),
                    ]),
                    evidence: evidence.clone(),
                });
            let scope = edge.properties.entry("scope".into()).or_default();
            if !scope.split(", ").any(|s| s == d.scope) {
                if !scope.is_empty() {
                    scope.push_str(", ");
                }
                scope.push_str(&d.scope);
            }
        }
        for member in &m.members {
            for inner in model.modules.iter().filter(|x| &x.dir == member) {
                let to = format!("{}:{}", inner.kind.tool_name().to_lowercase(), inner.dir);
                edges.insert(
                    (EdgeKind::Contains, key.clone(), to.clone()),
                    ImportEdge {
                        kind: EdgeKind::Contains,
                        from: (NodeKind::Module, key.clone()),
                        to: (NodeKind::Module, to),
                        properties: BTreeMap::new(),
                        evidence: evidence.clone(),
                    },
                );
            }
        }
    }
    Batch {
        source: "analysis:project_model".into(),
        revision: format!("sha256:{digest}"),
        basis: "read from the workspace's build files by the project model (SPEC-0048)".into(),
        nodes: nodes.into_values().collect(),
        edges: edges.into_values().collect(),
        additive: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Dependency, Module, ModuleKind};

    #[test]
    fn the_project_model_becomes_a_batch() {
        let dep = |name: &str, scope: &str| Dependency {
            name: name.into(),
            requirement: "1".into(),
            scope: scope.into(),
            resolved: None,
        };
        let mut root = Module::new(ModuleKind::Cargo, "ws".into(), ".");
        root.members = vec!["core".into()];
        let mut core = Module::new(ModuleKind::Cargo, "core".into(), "core");
        core.version = Some("0.1.0".into());
        core.dependencies = vec![
            dep("serde", "normal"),
            dep("serde", "dev"),
            dep("serde", "normal"),
        ];
        let model = ProjectModel {
            modules: vec![root, core],
            problems: Vec::new(),
        };
        let b = project_model_batch(&model);
        let keys: Vec<_> = b
            .nodes
            .iter()
            .map(|n| (n.kind.name(), n.key.as_str()))
            .collect();
        assert_eq!(
            keys,
            [
                ("module", "cargo:."),
                ("module", "cargo:core"),
                ("dependency", "cargo:serde")
            ]
        );
        assert_eq!(b.nodes[1].properties["version"], "0.1.0");
        assert_eq!(b.nodes[1].evidence, ["Cargo build file in core"]);
        let edges: Vec<_> = b
            .edges
            .iter()
            .map(|e| (e.kind.name(), e.from.1.as_str(), e.to.1.as_str()))
            .collect();
        assert_eq!(
            edges,
            [
                ("contains", "cargo:.", "cargo:core"),
                ("depends_on", "cargo:core", "cargo:serde")
            ]
        );
        assert_eq!(b.edges[1].properties["scope"], "normal, dev");
        assert!(b.revision.starts_with("sha256:") && b.revision.len() == 23);
        assert_eq!(project_model_batch(&model), b, "deterministic");
    }
}
