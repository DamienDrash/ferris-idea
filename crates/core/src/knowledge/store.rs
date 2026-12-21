//! The store of one workspace's graph: the file, writes, versions, retraction and purge
//! (`SPEC-0372` behaviours 1–18).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::model::{
    Actor, Edge, EdgeKind, Level, Node, NodeKind, Provenance, Retraction, State, Trust, Validity,
    check_key, check_state, id_number, is_url,
};
use crate::permissions::{GRANT_FILE, inside_workspace};

/// The format written and the newest one read (behaviour 17).
pub const FORMAT: u32 = 1;
/// The kind in the file's envelope.
pub const FILE_KIND: &str = "knowledge-graph";
/// The folder beside the grant file (behaviour 16).
pub const DIR: &str = "knowledge";
/// Nodes per workspace at most (behaviour 18).
pub const MAX_NODES: usize = 50_000;
/// Edges per workspace at most (behaviour 18).
pub const MAX_EDGES: usize = 200_000;
/// Previous versions kept per record (behaviour 9).
pub const MAX_HISTORY: usize = 20;

/// The file of the workspace `root` beside `grant_file` (behaviour 16).
pub fn knowledge_file(grant_file: &Path, root: &Path) -> PathBuf {
    let name = grant_file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = name.strip_suffix(GRANT_FILE).unwrap_or("");
    let hash = Sha256::digest(canon(root).to_string_lossy().as_bytes());
    let h: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
    grant_file
        .with_file_name(format!("{prefix}{DIR}"))
        .join(format!("{h}.sqlite"))
}

/// Whether `file` is a database of format 2 (behaviour 17a).
fn format2(file: &Path) -> bool {
    file.extension().is_some_and(|e| e == "sqlite")
}

fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Who writes and in which circumstances (behaviours 5 and 7).
pub struct Writer<'a> {
    /// The actor.
    pub actor: Actor,
    /// Whether the workspace is trusted (SPEC-0278).
    pub workspace_trusted: bool,
    /// Now, in seconds since the Unix epoch.
    pub now: u64,
    /// Whether a text holds a secret (the patterns of SPEC-0313 behaviour 6).
    pub has_secret: &'a (dyn Fn(&str) -> bool + Sync),
}

/// The content of a new version (behaviours 2, 5, 6, 11).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fact {
    /// The label; nodes only.
    pub label: Option<String>,
    /// The text; nodes only.
    pub text: Option<String>,
    /// Properties by name.
    pub properties: BTreeMap<String, String>,
    /// What it came from.
    pub source: String,
    /// The commit or schema version it was taken from.
    pub revision: Option<String>,
    /// The start of validity; default: now for a new record, the current start for a change.
    pub valid_from: Option<u64>,
    /// The end of validity.
    pub valid_until: Option<u64>,
    /// The level asked for.
    pub level: Option<Level>,
    /// Why.
    pub basis: String,
    /// What it rests on.
    pub evidence: Vec<String>,
}

/// What a write did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The record's id.
    pub id: String,
    /// Its version now.
    pub version: u32,
    /// Nothing was written: the same content by the same actor and source (behaviour 9).
    pub unchanged: bool,
    /// What the store decided on its own: a forced `untrusted`, a lowered trust.
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Envelope {
    kind: String,
    format: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Doc {
    #[serde(rename = "ferris-idea")]
    envelope: Envelope,
    workspace: String,
    next_node: u64,
    next_edge: u64,
    #[serde(default)]
    nodes: Vec<Node>,
    #[serde(default)]
    edges: Vec<Edge>,
}

/// The graph of one workspace (behaviours 16–18).
#[derive(Debug)]
pub struct KnowledgeStore {
    file: PathBuf,
    root: PathBuf,
    workspace: String,
    next_node: u64,
    next_edge: u64,
    nodes: BTreeMap<u64, Node>,
    edges: BTreeMap<u64, Edge>,
    /// The nodes of a kind and key, so a lookup stays quick in a large graph.
    by_key: BTreeMap<(NodeKind, String), BTreeSet<u64>>,
    /// The edges of a kind between two nodes.
    by_ends: BTreeMap<(EdgeKind, String, String), BTreeSet<u64>>,
    problems: Vec<String>,
    /// Nothing is written: the file or a record of it has a problem.
    blocked: bool,
}

/// The counters and records of a stored graph, in either format (behaviours 17, 17a).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Stored {
    pub workspace: String,
    pub next_node: u64,
    pub next_edge: u64,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

impl KnowledgeStore {
    /// An empty graph of `file` for the workspace `root`; a file inside the workspace is a
    /// problem (behaviour 16).
    pub(super) fn empty(file: &Path, root: &Path) -> KnowledgeStore {
        let mut store = KnowledgeStore {
            file: file.to_path_buf(),
            root: root.to_path_buf(),
            workspace: canon(root).to_string_lossy().into_owned(),
            next_node: 1,
            next_edge: 1,
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            by_key: BTreeMap::new(),
            by_ends: BTreeMap::new(),
            problems: Vec::new(),
            blocked: false,
        };
        if inside_workspace(file, root) {
            store.problem(format!(
                "{}: lies inside the workspace and is not used",
                file.display()
            ));
        }
        store
    }

    /// The file it reads and writes.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The counters and records as stored (behaviour 17a).
    pub(super) fn stored(&self) -> Stored {
        Stored {
            workspace: self.workspace.clone(),
            next_node: self.next_node,
            next_edge: self.next_edge,
            nodes: self.nodes.values().cloned().collect(),
            edges: self.edges.values().cloned().collect(),
        }
    }

    /// Reads `file` for the workspace `root`; a missing file is an empty graph.
    pub fn open(file: &Path, root: &Path, has_secret: &dyn Fn(&str) -> bool) -> KnowledgeStore {
        if format2(file) {
            // The first open moves a file of format 1 beside it; the file stays until the
            // database read back holds the same graph (behaviour 17a).
            let json = file.with_extension("json");
            if !file.exists()
                && json.exists()
                && let Err(why) = super::sqlite::migrate(&json, root, has_secret)
            {
                let mut store = KnowledgeStore::empty(file, root);
                store.problem(why);
                return store;
            }
            return KnowledgeStore::open_format2(file, root, has_secret);
        }
        let mut store = KnowledgeStore::empty(file, root);
        if store.blocked {
            return store;
        }
        let shown = file.display().to_string();
        let text = match std::fs::read_to_string(file) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return store,
            Err(e) => {
                store.problem(format!("{shown}: {e}"));
                return store;
            }
        };
        let doc = match read_doc(&text) {
            Ok(doc) => doc,
            Err(why) => {
                store.problem(format!("{shown}: {why}"));
                return store;
            }
        };
        store.admit(
            Stored {
                workspace: doc.workspace,
                next_node: doc.next_node,
                next_edge: doc.next_edge,
                nodes: doc.nodes,
                edges: doc.edges,
            },
            has_secret,
        );
        store
    }

    /// Takes the records of `doc` that pass the checks of behaviours 2–5, 15 and 18; the others
    /// are problems.
    pub(super) fn admit(&mut self, doc: Stored, has_secret: &dyn Fn(&str) -> bool) {
        let shown = self.file.display().to_string();
        let store = self;
        if doc.workspace != store.workspace {
            store.problem(format!(
                "{shown}: belongs to the workspace {}",
                doc.workspace
            ));
            return;
        }
        if doc.nodes.len() > MAX_NODES || doc.edges.len() > MAX_EDGES {
            store.problem(format!(
                "{shown}: holds more than {MAX_NODES} nodes or {MAX_EDGES} edges"
            ));
            return;
        }
        store.next_node = doc.next_node.max(1);
        store.next_edge = doc.next_edge.max(1);
        for n in doc.nodes {
            let checked = id_number(&n.id, 'n')
                .ok_or_else(|| "no node id".to_owned())
                .and_then(|k| {
                    check_key(&n.key, has_secret)?;
                    check_versions(&n.current, &n.history, true, has_secret)?;
                    Ok(k)
                });
            match checked {
                Ok(k) => {
                    store.next_node = store.next_node.max(k + 1);
                    store.index_node(k, &n);
                    store.nodes.insert(k, n);
                }
                Err(why) => store.problem(format!("{shown}: node {} is left out: {why}", n.id)),
            }
        }
        for e in doc.edges {
            let ends = store.node_id_known(&e.from) && store.node_id_known(&e.to) && e.from != e.to;
            let checked = id_number(&e.id, 'e')
                .ok_or_else(|| "no edge id".to_owned())
                .and_then(|k| {
                    if ends {
                        Ok(k)
                    } else {
                        Err("its end nodes are not in the file".into())
                    }
                })
                .and_then(|k| {
                    check_versions(&e.current, &e.history, false, has_secret).map(|()| k)
                });
            match checked {
                Ok(k) => {
                    store.next_edge = store.next_edge.max(k + 1);
                    store.index_edge(k, &e);
                    store.edges.insert(k, e);
                }
                Err(why) => store.problem(format!("{shown}: edge {} is left out: {why}", e.id)),
            }
        }
    }

    fn index_node(&mut self, k: u64, n: &Node) {
        self.by_key
            .entry((n.kind, n.key.clone()))
            .or_default()
            .insert(k);
    }

    fn index_edge(&mut self, k: u64, e: &Edge) {
        (self.by_ends.entry((e.kind, e.from.clone(), e.to.clone())))
            .or_default()
            .insert(k);
    }

    /// Every node of `kind` and `key`, retracted ones too, in id order.
    pub(super) fn nodes_with(&self, kind: NodeKind, key: &str) -> impl Iterator<Item = &Node> {
        (self.by_key.get(&(kind, key.to_owned())).into_iter())
            .flatten()
            .filter_map(|k| self.nodes.get(k))
    }

    /// Every edge of `kind` from `from` to `to`, retracted and ended ones too, in id order.
    pub(super) fn edges_joining(
        &self,
        kind: EdgeKind,
        from: &str,
        to: &str,
    ) -> impl Iterator<Item = &Edge> {
        (self
            .by_ends
            .get(&(kind, from.to_owned(), to.to_owned()))
            .into_iter())
        .flatten()
        .filter_map(|k| self.edges.get(k))
    }

    pub(super) fn problem(&mut self, p: String) {
        self.problems.push(p);
        self.blocked = true;
    }

    fn node_id_known(&self, id: &str) -> bool {
        id_number(id, 'n').is_some_and(|k| self.nodes.contains_key(&k))
    }

    /// Problems of the file and its records; while there is one, nothing is written.
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    /// The readable nodes in id order.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }

    /// The readable edges in id order.
    pub fn edges(&self) -> impl Iterator<Item = &Edge> {
        self.edges.values()
    }

    /// The node `id`.
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.get(&id_number(id, 'n')?)
    }

    /// The edge `id`.
    pub fn edge(&self, id: &str) -> Option<&Edge> {
        self.edges.get(&id_number(id, 'e')?)
    }

    /// The node of `kind` and `key` that is not retracted (behaviour 20).
    pub fn find(&self, kind: NodeKind, key: &str) -> Option<&Node> {
        self.nodes_with(kind, key)
            .find(|n| n.current.retracted.is_none())
    }

    /// Whether the edge holds at `t`: it and both its end nodes (behaviour 11).
    pub fn edge_holds_at(&self, e: &Edge, t: u64) -> bool {
        let end = |id: &str| self.node(id).is_some_and(|n| n.current.holds_at(t));
        e.current.holds_at(t) && end(&e.from) && end(&e.to)
    }

    /// The record ids among `state`'s evidence that are retracted or purged (behaviour 13).
    pub fn stale_evidence(&self, state: &State) -> Vec<String> {
        let gone = |id: &str| match (self.node(id), self.edge(id)) {
            (Some(n), _) => n.current.retracted.is_some(),
            (_, Some(e)) => e.current.retracted.is_some(),
            _ => true,
        };
        state
            .trust
            .evidence
            .iter()
            .filter(|e| record_id(e) && gone(e))
            .cloned()
            .collect()
    }

    /// The level that counts for `min_trust`: `inferred` at most while evidence is stale
    /// (behaviour 13).
    pub fn effective_level(&self, state: &State) -> Level {
        if self.stale_evidence(state).is_empty() {
            state.trust.level
        } else {
            state.trust.level.min(Level::Inferred)
        }
    }

    pub(super) fn writable(&self) -> Result<(), String> {
        if self.blocked {
            return Err(format!(
                "{} has problems, so nothing is written to it: {}",
                self.file.display(),
                self.problems.join("; ")
            ));
        }
        Ok(())
    }

    /// The version `fact` would write by `writer` after `current` (behaviours 5–7, 10, 13, 15).
    fn settle(
        &self,
        fact: Fact,
        writer: &Writer,
        current: Option<&State>,
        node: bool,
    ) -> Result<(State, Vec<String>), String> {
        let mut notes = Vec::new();
        let mut level = fact.level.ok_or("a trust level is required")?;
        if level > writer.actor.highest() {
            return Err(format!(
                "{} cannot write `{}`: the highest level it writes is `{}`",
                super::model::actor_words(&writer.actor),
                level.name(),
                writer.actor.highest().name()
            ));
        }
        let outside = if is_url(&fact.source) {
            Some("its source is a URL")
        } else if !writer.workspace_trusted {
            Some("the workspace is not trusted")
        } else {
            None
        };
        if let Some(why) = outside.filter(|_| level > Level::Untrusted) {
            notes.push(format!("written as `untrusted`: {why}"));
            level = Level::Untrusted;
        }
        for e in fact.evidence.iter().filter(|e| record_id(e)) {
            if self.node(e).is_none() && self.edge(e).is_none() {
                return Err(format!("the evidence {e} names no record"));
            }
        }
        let from = fact
            .valid_from
            .or(current.map(|c| c.validity.from))
            .unwrap_or(writer.now);
        let state = State {
            version: current.map_or(1, |c| c.version + 1),
            label: fact.label,
            text: fact.text,
            properties: fact.properties,
            provenance: Provenance {
                actor: writer.actor.clone(),
                source: fact.source,
                recorded: writer.now,
                revision: fact.revision,
            },
            validity: Validity {
                from,
                until: fact.valid_until,
            },
            trust: Trust {
                level,
                basis: fact.basis,
                evidence: fact.evidence,
            },
            retracted: None,
        };
        check_state(&state, node, writer.has_secret)?;
        if let Some(c) = current.filter(|c| c.trust.level > level) {
            notes.push(format!(
                "trust went down from `{}` to `{}`",
                c.trust.level.name(),
                level.name()
            ));
        }
        Ok((state, notes))
    }

    /// Adds a node (behaviours 1, 2, 4).
    pub fn add_node(
        &mut self,
        kind: NodeKind,
        key: &str,
        fact: Fact,
        writer: &Writer,
    ) -> Result<Outcome, String> {
        self.writable()?;
        check_key(key, writer.has_secret)?;
        if let Some(n) = self.find(kind, key) {
            return Err(format!(
                "node {} already has the kind {} and this key; change it instead",
                n.id,
                kind.name()
            ));
        }
        if self.nodes.len() >= MAX_NODES {
            return Err(format!("a workspace holds at most {MAX_NODES} nodes"));
        }
        let (current, notes) = self.settle(fact, writer, None, true)?;
        let id = format!("n{}", self.next_node);
        self.next_node += 1;
        let node = Node {
            id: id.clone(),
            kind,
            key: key.to_owned(),
            current,
            history: Vec::new(),
            history_dropped: 0,
        };
        self.index_node(self.next_node - 1, &node);
        self.nodes.insert(self.next_node - 1, node);
        Ok(Outcome {
            id,
            version: 1,
            unchanged: false,
            notes,
        })
    }

    /// Adds an edge (behaviours 1, 3, 4).
    pub fn add_edge(
        &mut self,
        kind: EdgeKind,
        from: &str,
        to: &str,
        fact: Fact,
        writer: &Writer,
    ) -> Result<Outcome, String> {
        self.writable()?;
        for end in [from, to] {
            match self.node(end) {
                None => return Err(format!("there is no node {end}")),
                Some(n) if n.current.retracted.is_some() => {
                    return Err(format!("node {end} is retracted"));
                }
                Some(_) => {}
            }
        }
        if from == to {
            return Err("an edge needs two different nodes".into());
        }
        let live = |e: &&Edge| e.current.retracted.is_none() && e.current.validity.until.is_none();
        if let Some(e) = self.edges_joining(kind, from, to).find(live) {
            return Err(format!(
                "edge {} already joins {from} to {to} as {}",
                e.id,
                kind.name()
            ));
        }
        if self.edges.len() >= MAX_EDGES {
            return Err(format!("a workspace holds at most {MAX_EDGES} edges"));
        }
        let (current, notes) = self.settle(fact, writer, None, false)?;
        let id = format!("e{}", self.next_edge);
        self.next_edge += 1;
        let edge = Edge {
            id: id.clone(),
            kind,
            from: from.to_owned(),
            to: to.to_owned(),
            current,
            history: Vec::new(),
            history_dropped: 0,
        };
        self.index_edge(self.next_edge - 1, &edge);
        self.edges.insert(self.next_edge - 1, edge);
        Ok(Outcome {
            id,
            version: 1,
            unchanged: false,
            notes,
        })
    }

    /// Writes the next version of the record `id` with `fact` (behaviours 9, 10).
    pub fn change(&mut self, id: &str, fact: Fact, writer: &Writer) -> Result<Outcome, String> {
        self.writable()?;
        let (node, current) = match (self.node(id), self.edge(id)) {
            (Some(n), _) => (true, n.current.clone()),
            (_, Some(e)) => (false, e.current.clone()),
            _ => return Err(format!("there is no record {id}")),
        };
        if current.retracted.is_some() {
            return Err(format!(
                "{id} is retracted; write the fact again as a new record"
            ));
        }
        let (mut next, notes) = self.settle(fact, writer, Some(&current), node)?;
        let same = State {
            version: current.version,
            provenance: current.provenance.clone(),
            ..next.clone()
        };
        let same_writer = current.provenance.actor == next.provenance.actor
            && current.provenance.source == next.provenance.source
            && current.provenance.revision == next.provenance.revision;
        if same == current && same_writer {
            return Ok(Outcome {
                id: id.to_owned(),
                version: current.version,
                unchanged: true,
                notes,
            });
        }
        next.version = current.version + 1;
        let version = next.version;
        self.replace(id, next);
        Ok(Outcome {
            id: id.to_owned(),
            version,
            unchanged: false,
            notes,
        })
    }

    /// Puts `next` in place of the current version of `id`, keeping the history (behaviour 9).
    fn replace(&mut self, id: &str, next: State) {
        let slot = if let Some(k) = id_number(id, 'n') {
            self.nodes
                .get_mut(&k)
                .map(|n| (&mut n.current, &mut n.history, &mut n.history_dropped))
        } else {
            let k = id_number(id, 'e').unwrap_or(0);
            self.edges
                .get_mut(&k)
                .map(|e| (&mut e.current, &mut e.history, &mut e.history_dropped))
        };
        if let Some((current, history, dropped)) = slot {
            history.push(std::mem::replace(current, next));
            while history.len() > MAX_HISTORY {
                history.remove(0);
                *dropped += 1;
            }
        }
    }

    /// Retracts the record `id` and, for a node, every edge at it that is not retracted yet;
    /// answers the retracted ids (behaviour 12).
    pub fn retract(
        &mut self,
        id: &str,
        reason: &str,
        writer: &Writer,
    ) -> Result<Vec<String>, String> {
        self.writable()?;
        let current = match (self.node(id), self.edge(id)) {
            (Some(n), _) => n.current.clone(),
            (_, Some(e)) => e.current.clone(),
            _ => return Err(format!("there is no record {id}")),
        };
        if current.retracted.is_some() {
            return Err(format!("{id} is retracted already"));
        }
        let by = writer.actor.clone();
        let mut ids = vec![id.to_owned()];
        if id.starts_with('n') {
            ids.extend(
                self.edges
                    .values()
                    .filter(|e| (e.from == id || e.to == id) && e.current.retracted.is_none())
                    .map(|e| e.id.clone()),
            );
        }
        let mut retracted = Vec::new();
        for (i, rid) in ids.iter().enumerate() {
            let why = if i == 0 {
                reason.to_owned()
            } else {
                format!("end node {id} retracted")
            };
            let state = if i == 0 {
                current.clone()
            } else {
                self.edge(rid)
                    .map(|e| e.current.clone())
                    .unwrap_or_else(|| current.clone())
            };
            let next = State {
                version: state.version + 1,
                retracted: Some(Retraction {
                    at: writer.now,
                    by: by.clone(),
                    reason: why,
                }),
                ..state
            };
            check_state(&next, rid.starts_with('n'), writer.has_secret)?;
            retracted.push((rid.clone(), next));
        }
        for (rid, next) in retracted {
            self.replace(&rid, next);
        }
        Ok(ids)
    }

    /// Deletes the node `id` with its edges, or the edge `id`, for good: the person's right only,
    /// which no MCP tool reaches (behaviour 14). Answers the deleted ids.
    pub fn purge_as_person(&mut self, id: &str) -> Result<Vec<String>, String> {
        self.writable()?;
        if let Some(k) = id_number(id, 'n').filter(|k| self.nodes.contains_key(k)) {
            self.nodes.remove(&k);
            let at: Vec<u64> = self
                .edges
                .iter()
                .filter(|(_, e)| e.from == id || e.to == id)
                .map(|(k, _)| *k)
                .collect();
            let mut ids = vec![id.to_owned()];
            for k in at {
                ids.extend(self.edges.remove(&k).map(|e| e.id));
            }
            self.reindex();
            return Ok(ids);
        }
        match id_number(id, 'e').and_then(|k| self.edges.remove(&k)) {
            Some(e) => {
                self.reindex();
                Ok(vec![e.id])
            }
            None => Err(format!("there is no record {id}")),
        }
    }

    fn reindex(&mut self) {
        self.by_key.clear();
        self.by_ends.clear();
        let nodes = std::mem::take(&mut self.nodes);
        let edges = std::mem::take(&mut self.edges);
        for (k, n) in &nodes {
            self.index_node(*k, n);
        }
        for (k, e) in &edges {
            self.index_edge(*k, e);
        }
        self.nodes = nodes;
        self.edges = edges;
    }

    /// The file's text: format 1, records in id order, fields in a fixed order (behaviour 17).
    pub fn to_json(&self) -> Result<String, String> {
        let doc = Doc {
            envelope: Envelope {
                kind: FILE_KIND.into(),
                format: FORMAT,
            },
            workspace: self.workspace.clone(),
            next_node: self.next_node,
            next_edge: self.next_edge,
            nodes: self.nodes.values().cloned().collect(),
            edges: self.edges.values().cloned().collect(),
        };
        let mut text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
        text.push('\n');
        Ok(text)
    }

    /// Writes the file atomically, owner-only (behaviours 16, 17, 17a); refuses a graph over the
    /// limits or with a secret, checked again with `has_secret` (behaviours 15, 18).
    pub fn save(&self, has_secret: &dyn Fn(&str) -> bool) -> Result<(), String> {
        self.writable()?;
        if inside_workspace(&self.file, &self.root) {
            return Err(format!(
                "{}: lies inside the workspace and is never written",
                self.file.display()
            ));
        }
        let shown = |why: String| format!("{}: {why}", self.file.display());
        if format2(&self.file) {
            return super::sqlite::write(&self.file, &self.stored(), has_secret).map_err(shown);
        }
        check_graph(&self.stored(), has_secret).map_err(shown)?;
        let text = self.to_json()?;
        write_private(&self.file, &text).map_err(|e| format!("{}: {e}", self.file.display()))
    }
}

/// `n12` or `e3`.
fn record_id(s: &str) -> bool {
    id_number(s, 'n').is_some() || id_number(s, 'e').is_some()
}

/// A graph over the limits or with a secret is refused before it is written (behaviours 15, 18;
/// defence in depth: every write and every read refuses a secret already).
pub(super) fn check_graph(doc: &Stored, has_secret: &dyn Fn(&str) -> bool) -> Result<(), String> {
    if doc.nodes.len() > MAX_NODES || doc.edges.len() > MAX_EDGES {
        return Err(format!(
            "a workspace holds at most {MAX_NODES} nodes and {MAX_EDGES} edges"
        ));
    }
    for n in &doc.nodes {
        check_key(&n.key, has_secret).map_err(|why| format!("node {}: {why}", n.id))?;
        check_versions(&n.current, &n.history, true, has_secret)
            .map_err(|why| format!("node {}: {why}", n.id))?;
    }
    for e in &doc.edges {
        check_versions(&e.current, &e.history, false, has_secret)
            .map_err(|why| format!("edge {}: {why}", e.id))?;
    }
    Ok(())
}

fn check_versions(
    current: &State,
    history: &[State],
    node: bool,
    has_secret: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    for s in history.iter().chain(std::iter::once(current)) {
        check_state(s, node, has_secret)?;
    }
    Ok(())
}

fn read_doc(text: &str) -> Result<Doc, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("not a knowledge graph: {e}"))?;
    let envelope = value.get("ferris-idea");
    let kind = envelope
        .and_then(|e| e.get("kind"))
        .and_then(|k| k.as_str());
    if kind != Some(FILE_KIND) {
        return Err(format!(
            "not a knowledge graph: the envelope's kind is not `{FILE_KIND}`"
        ));
    }
    let format = envelope
        .and_then(|e| e.get("format"))
        .and_then(|f| f.as_u64())
        .unwrap_or(0);
    if format > u64::from(FORMAT) {
        return Err(format!(
            "written by a newer Ferris IDEA, format {format}; this version reads up to {FORMAT}"
        ));
    }
    serde_json::from_value(value).map_err(|e| format!("not a knowledge graph: {e}"))
}

/// Writes `text` atomically, readable by its owner only ([`crate::private_fs`]).
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        crate::private_fs::create_dir_all(dir)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".tmp-{}", std::process::id()));
    let tmp = path.with_file_name(name);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    let written = crate::private_fs::open(&tmp, &mut options)
        .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&tmp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}
