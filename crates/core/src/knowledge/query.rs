//! Queries of the knowledge graph: what holds at a time with a least trust, neighbours, the
//! shortest path with its weakest link, and the graph as it was known at a time (`SPEC-0372`
//! behaviours 20–25).

use std::collections::{BTreeMap, VecDeque};

use super::model::{Edge, EdgeKind, Level, Node, NodeKind, State, id_number};
use super::store::KnowledgeStore;

/// Neighbours at most per answer (behaviour 22).
pub const MAX_NEIGHBOURS: usize = 1000;
/// Hops a path takes at most (behaviour 23).
pub const MAX_HOPS: usize = 8;
/// Records per page of `holding` at most (behaviour 24).
pub const MAX_PAGE: usize = 5000;

/// What a query sees (behaviours 21 and 25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    /// The time the records must hold at.
    pub at: u64,
    /// The time the graph is read as it was known then; `None` for now.
    pub known_at: Option<u64>,
    /// The least level, counting stale evidence (behaviour 13).
    pub min_trust: Level,
}

impl View {
    /// Everything that holds at `at`, as known now.
    pub fn at(at: u64) -> View {
        View {
            at,
            known_at: None,
            min_trust: Level::Untrusted,
        }
    }
}

/// Which edges at a node (behaviour 22).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Edges that start at the node.
    Out,
    /// Edges that end at the node.
    In,
    /// Both.
    Both,
}

/// The neighbours of a node (behaviour 22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neighbours {
    /// Edge id and the id of the node at its other end, in order.
    pub items: Vec<(String, String)>,
    /// Neighbours left out for the limit.
    pub left_out: usize,
}

/// A shortest chain between two nodes (behaviour 23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Path {
    /// The node ids in order, from the start to the end.
    pub nodes: Vec<String>,
    /// The edge ids in order.
    pub edges: Vec<String>,
    /// The lowest level on the chain and the first record that has it.
    pub weakest: (Level, String),
}

/// How a path is searched (behaviour 23).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathOptions {
    /// Follow edges only from their start to their end.
    pub directed: bool,
    /// Only these edge kinds; all when empty.
    pub kinds: Vec<EdgeKind>,
    /// Hops at most (1 to 8); 4 when `None`.
    pub max_hops: Option<usize>,
}

/// A page of the records that hold (behaviour 24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holding {
    /// Node ids on this page, in id order.
    pub nodes: Vec<String>,
    /// Edge ids on this page, in id order, after the nodes.
    pub edges: Vec<String>,
    /// Records that hold in all.
    pub total: usize,
}

/// The version of a record as known at `k` (behaviour 25): the newest version recorded at or
/// before `k`, a retraction counting only when it was recorded by then.
pub fn known_version<'a>(current: &'a State, history: &'a [State], k: u64) -> Option<&'a State> {
    std::iter::once(current)
        .chain(history.iter().rev())
        .filter(|s| s.retracted.as_ref().is_none_or(|r| r.at <= k))
        .find(|s| s.provenance.recorded <= k)
}

impl KnowledgeStore {
    fn version_seen<'a>(
        &self,
        current: &'a State,
        history: &'a [State],
        v: &View,
    ) -> Option<&'a State> {
        let s = match v.known_at {
            Some(k) => known_version(current, history, k)?,
            None => current,
        };
        (s.holds_at(v.at) && self.effective_level(s) >= v.min_trust).then_some(s)
    }

    /// The version of `n` the view sees, if any (behaviour 21).
    pub fn node_seen<'a>(&self, n: &'a Node, v: &View) -> Option<&'a State> {
        self.version_seen(&n.current, &n.history, v)
    }

    /// The version of `e` the view sees, if any: only while both its ends are seen too.
    pub fn edge_seen<'a>(&self, e: &'a Edge, v: &View) -> Option<&'a State> {
        let end = |id: &str| {
            self.node(id)
                .is_some_and(|n| self.node_seen(n, v).is_some())
        };
        let s = self.version_seen(&e.current, &e.history, v)?;
        (end(&e.from) && end(&e.to)).then_some(s)
    }

    fn seen_node(&self, id: &str, v: &View) -> Result<&Node, String> {
        let n = self
            .node(id)
            .ok_or_else(|| format!("there is no node {id}"))?;
        self.node_seen(n, v)
            .map(|_| n)
            .ok_or_else(|| format!("{id} does not hold in this view"))
    }

    /// The edges at the node `id` with the node at their other end (behaviour 22).
    pub fn neighbours(
        &self,
        id: &str,
        direction: Direction,
        kinds: &[EdgeKind],
        v: &View,
        limit: usize,
    ) -> Result<Neighbours, String> {
        self.seen_node(id, v)?;
        let mut found: Vec<(EdgeKind, NodeKind, &str, u64, &Edge, &str)> = Vec::new();
        for e in self.edges() {
            let other = match direction {
                Direction::Out | Direction::Both if e.from == id => &e.to,
                Direction::In | Direction::Both if e.to == id => &e.from,
                _ => continue,
            };
            if (!kinds.is_empty() && !kinds.contains(&e.kind)) || self.edge_seen(e, v).is_none() {
                continue;
            }
            let Some(o) = self.node(other) else { continue };
            found.push((
                e.kind,
                o.kind,
                &o.key,
                id_number(&e.id, 'e').unwrap_or(0),
                e,
                other,
            ));
        }
        found.sort_by(|a, b| (a.0, a.1, a.2, a.3).cmp(&(b.0, b.1, b.2, b.3)));
        let limit = limit.clamp(1, MAX_NEIGHBOURS);
        let left_out = found.len().saturating_sub(limit);
        let items = found
            .into_iter()
            .take(limit)
            .map(|(_, _, _, _, e, o)| (e.id.clone(), o.to_owned()))
            .collect();
        Ok(Neighbours { items, left_out })
    }

    /// A shortest chain of edges from `from` to `to` (behaviour 23). Breadth-first in edge id
    /// order: the first chain found is the one whose edge ids, read in order, are smallest.
    pub fn path(
        &self,
        from: &str,
        to: &str,
        v: &View,
        options: &PathOptions,
    ) -> Result<Path, String> {
        let max = options.max_hops.unwrap_or(4);
        if !(1..=MAX_HOPS).contains(&max) {
            return Err(format!("max_hops must be 1 to {MAX_HOPS}"));
        }
        self.seen_node(from, v)?;
        self.seen_node(to, v)?;
        // Adjacency in edge id order (the edges iterate in id order).
        let mut next: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
        for e in self.edges() {
            if (!options.kinds.is_empty() && !options.kinds.contains(&e.kind))
                || self.edge_seen(e, v).is_none()
            {
                continue;
            }
            next.entry(&e.from).or_default().push((&e.id, &e.to));
            if !options.directed {
                next.entry(&e.to).or_default().push((&e.id, &e.from));
            }
        }
        let mut came: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
        let mut queue = VecDeque::from([(from, 0usize)]);
        while let Some((at, hops)) = queue.pop_front() {
            if at == to || hops == max {
                continue;
            }
            for (edge, other) in next.get(at).into_iter().flatten() {
                if *other != from && !came.contains_key(other) {
                    came.insert(other, (edge, at));
                    queue.push_back((other, hops + 1));
                }
            }
        }
        if from != to && !came.contains_key(to) {
            return Err(format!("no path within {max} hops"));
        }
        let (mut nodes, mut edges) = (vec![to.to_owned()], Vec::new());
        let mut at = to;
        while let Some((edge, prev)) = came.get(at).filter(|_| at != from) {
            edges.push((*edge).to_owned());
            nodes.push((*prev).to_owned());
            at = prev;
        }
        nodes.reverse();
        edges.reverse();
        let weakest = self.weakest(&nodes, &edges, v);
        Ok(Path {
            nodes,
            edges,
            weakest,
        })
    }

    /// The lowest level on a chain, read along it, and the first record with it.
    fn weakest(&self, nodes: &[String], edges: &[String], v: &View) -> (Level, String) {
        let mut chain = Vec::new();
        for (i, n) in nodes.iter().enumerate() {
            chain.push(n);
            if let Some(e) = edges.get(i) {
                chain.push(e);
            }
        }
        let level = |id: &str| {
            let s = match (self.node(id), self.edge(id)) {
                (Some(n), _) => self.node_seen(n, v),
                (_, Some(e)) => self.edge_seen(e, v),
                _ => None,
            };
            s.map_or(Level::Untrusted, |s| self.effective_level(s))
        };
        let mut weakest = (Level::Confirmed, String::new());
        for id in chain {
            let l = level(id);
            if weakest.1.is_empty() || l < weakest.0 {
                weakest = (l, id.clone());
            }
        }
        weakest
    }

    /// The nodes (of `kinds`, all when empty) and edges that hold in the view, nodes first, in
    /// id order, from `offset` on (behaviour 24).
    pub fn holding(&self, v: &View, kinds: &[NodeKind], limit: usize, offset: usize) -> Holding {
        let nodes: Vec<&Node> = self
            .nodes()
            .filter(|n| kinds.is_empty() || kinds.contains(&n.kind))
            .filter(|n| self.node_seen(n, v).is_some())
            .collect();
        let edges: Vec<&Edge> = self
            .edges()
            .filter(|e| self.edge_seen(e, v).is_some())
            .collect();
        let total = nodes.len() + edges.len();
        let limit = limit.clamp(1, MAX_PAGE);
        let page: Vec<String> = nodes
            .iter()
            .map(|n| n.id.clone())
            .chain(edges.iter().map(|e| e.id.clone()))
            .skip(offset)
            .take(limit)
            .collect();
        let (nodes, edges) = page.into_iter().partition(|id| id.starts_with('n'));
        Holding {
            nodes,
            edges,
            total,
        }
    }
}
