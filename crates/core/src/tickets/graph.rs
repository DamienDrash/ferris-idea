//! The task graph over work items (`SPEC-0359`, ROADMAP M12.2): the items of a store as one
//! directed graph of dependencies — cycles, derived graph states, the ready set, remaining depths,
//! the critical path, why an item is blocked — and the replay of the event logs that rebuilds
//! states and dependencies independent of the order of their lines.
//!
//! Everything here reads; nothing writes. The order of every list depends only on states,
//! priorities, dependencies, times and ids, never on item text (behaviour 18).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde_json::Value;

use super::across::{self, Across, Reading, Reference};
use super::{Event, Item, Loaded, Priority, State, Ticket};

/// What the event log of one item rebuilds (behaviours 10, 11).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Replayed {
    /// The state reached along the transition table; `None` when the log does not reach one.
    pub state: Option<State>,
    /// The dependencies reached.
    pub depends_on: BTreeSet<String>,
    /// Per dependency, the actor of the line that added it last.
    pub added_by: BTreeMap<String, String>,
    /// Whether every `state` line fitted the chain.
    pub states_complete: bool,
    /// Whether every `depends_on` line fitted the chain.
    pub dependencies_complete: bool,
}

fn ids(v: &Value) -> BTreeSet<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn state_of(v: &Value) -> Option<State> {
    v.as_str().and_then(State::from_name)
}

/// Applies the lines of `field` as a chain from `start`: each time the line not yet applied whose
/// `old` equals the value reached, the earliest by time, then id, then text (behaviour 10).
/// Answers the lines in the order applied and whether every line was used.
fn chain<'a, T: PartialEq>(
    events: &'a [Event],
    field: &str,
    start: T,
    read: impl Fn(&Value) -> Option<T>,
    legal: impl Fn(&T, &T) -> bool,
) -> (T, Vec<&'a Event>, bool) {
    let mut left: Vec<&Event> = events.iter().filter(|e| e.field == field).collect();
    left.sort_by(|a, b| {
        (a.time, &a.id, a.new.to_string()).cmp(&(b.time, &b.id, b.new.to_string()))
    });
    let mut now = start;
    let mut applied = Vec::new();
    while let Some(i) = left.iter().position(|e| {
        read(&e.old).is_some_and(|old| old == now)
            && read(&e.new).is_some_and(|new| legal(&now, &new))
    }) {
        let e = left.remove(i);
        if let Some(new) = read(&e.new) {
            now = new;
        }
        applied.push(e);
    }
    (now, applied, left.is_empty())
}

/// Rebuilds the state and the dependencies of one item from its event log alone (behaviours 9–11).
pub fn replay(events: &[Event]) -> Replayed {
    let created: Vec<&Event> = events.iter().filter(|e| e.field == "created").collect();
    let [created] = created.as_slice() else {
        return Replayed::default();
    };
    let Some(first) = created.new.get("state").and_then(state_of) else {
        return Replayed::default();
    };
    let start = created.new.get("depends_on").map(ids).unwrap_or_default();
    let (state, _, states_complete) =
        chain(events, "state", first, state_of, |a, b| a.may_go_to(*b));
    let (depends_on, applied, dependencies_complete) = chain(
        events,
        "depends_on",
        start.clone(),
        |v| v.is_array().then(|| ids(v)),
        |_, _| true,
    );
    let mut added_by: BTreeMap<String, String> = start
        .iter()
        .map(|d| (d.clone(), created.actor.clone()))
        .collect();
    let mut reached = start;
    for e in applied {
        let new = ids(&e.new);
        for d in new.difference(&reached) {
            added_by.insert(d.clone(), e.actor.clone());
        }
        added_by.retain(|d, _| new.contains(d));
        reached = new;
    }
    Replayed {
        state: Some(state),
        depends_on,
        added_by,
        states_complete,
        dependencies_complete,
    }
}

/// Whether the dependencies of `item` are those its event log rebuilds, every dependency line
/// fitting the chain (behaviour 10).
pub fn dependencies_verified(item: &Item, events: &[Event]) -> bool {
    let r = replay(events);
    r.state.is_some() && r.dependencies_complete && r.depends_on == item.depends_on
}

/// Who added the dependency `on` of `ticket`, from its replayed log; `None` when the log does not
/// say, which counts as a person (behaviour 11).
pub fn added_by(ticket: &Ticket, on: &str) -> Option<String> {
    let r = replay(&ticket.events);
    if r.state.is_none() || !r.dependencies_complete || r.depends_on != ticket.item.depends_on {
        return None;
    }
    r.added_by.get(on).cloned()
}

/// The shortest cycle from `start` back to it along `next` (which lists in a fixed order), as
/// the nodes with `start` first and last (behaviour 3).
pub(super) fn shortest_cycle<T: Ord + Clone>(
    start: &T,
    next: impl Fn(&T) -> Vec<T>,
) -> Option<Vec<T>> {
    let mut back: BTreeMap<T, T> = BTreeMap::new();
    let mut queue = VecDeque::from([start.clone()]);
    while let Some(v) = queue.pop_front() {
        for w in next(&v) {
            if &w == start {
                let mut path = vec![v.clone()];
                let mut at = v.clone();
                while &at != start {
                    at = back[&at].clone();
                    path.push(at.clone());
                }
                path.reverse();
                path.push(start.clone());
                return Some(path);
            }
            if !back.contains_key(&w) {
                back.insert(w.clone(), v.clone());
                queue.push_back(w);
            }
        }
    }
    None
}

/// Whether the item still needs work: neither done nor cancelled (behaviour 7).
fn unfinished(s: State) -> bool {
    !matches!(s, State::Done | State::Cancelled)
}

/// The open dependencies of `item` in `loaded`, as `KEY (state)` or `id (missing)`, sorted by
/// key (behaviours 2, 5); references to other projects are left to `SPEC-0373`.
pub fn open_dependencies(loaded: &Loaded, item: &Item) -> Vec<String> {
    let mut open: Vec<String> = item
        .depends_on
        .iter()
        .filter(|d| !across::is_reference(d))
        .filter_map(|d| match loaded.tickets.iter().find(|t| &t.item.id == d) {
            Some(t) if t.item.state == State::Done => None,
            Some(t) => Some(format!("{} ({})", t.key, t.item.state)),
            None => Some(format!("{d} (missing)")),
        })
        .collect();
    open.sort();
    open
}

/// A cycle that `item`'s dependencies would close, as ids from the item back to it; `None` when
/// there is none (behaviour 3). The shortest such cycle, smaller ids first among equals.
pub fn cycle_through(loaded: &Loaded, item: &Item) -> Option<Vec<String>> {
    shortest_cycle(&item.id, |id: &String| -> Vec<String> {
        if *id == item.id {
            item.depends_on.iter().cloned().collect()
        } else {
            loaded
                .tickets
                .iter()
                .find(|t| &t.item.id == id)
                .map(|t| t.item.depends_on.iter().cloned().collect())
                .unwrap_or_default()
        }
    })
}

/// One item in the graph (behaviours 4, 7).
#[derive(Debug, Clone)]
pub struct Node<'a> {
    /// The item as read.
    pub ticket: &'a Ticket,
    /// The graph state (behaviour 4).
    pub graph_state: State,
    /// Dependencies that exist and are not done, by index.
    pub open: Vec<usize>,
    /// Dependencies not in the store, by id; references to other projects are not among them.
    pub missing: Vec<String>,
    /// The references to items of other projects with their readings, by text (`SPEC-0373`).
    pub references: Vec<(Reference, Reading)>,
    /// The references that block, by index into `references` (`SPEC-0373` behaviour 5).
    pub open_references: Vec<usize>,
    /// The cycle through other projects it is on, as keys (`SPEC-0373` behaviour 9).
    pub cross_cycle: Option<Vec<String>>,
    /// Items that depend on it, by index.
    pub blocks: Vec<usize>,
    /// The cycle it is in, by index into [`Graph::cycles`].
    pub cycle: Option<usize>,
    /// Remaining depth; `None` when finished or in a cycle (behaviour 7).
    pub depth: Option<usize>,
    /// Unfinished items that depend on it directly or indirectly (behaviour 6).
    pub unblocks: usize,
    /// Whether its dependencies are those its event log rebuilds (behaviour 10).
    pub dependencies_verified: bool,
}

/// A reason why an item is blocked, in the fixed order of behaviour 8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// It is in this cycle (indices, first again at the end).
    Cycle(Vec<usize>),
    /// It is on this cycle through other projects (keys, first again at the end; `SPEC-0373`).
    CrossCycle(Vec<String>),
    /// It waits for this item.
    Dependency(usize),
    /// It depends on an id that is not in the store.
    Missing(String),
    /// It waits for an item of another project, by reference text (`SPEC-0373` behaviour 7).
    Reference(String, Reading),
    /// Its stored state is `blocked`.
    StoredBlocked,
}

/// A root blocker: an item, or an id missing from the store (behaviour 8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Root {
    /// An item of the store, by index.
    Item(usize),
    /// An id not in the store.
    Missing(String),
    /// A reference to another project's item that blocks, by text (`SPEC-0373` behaviour 7).
    Reference(String),
}

/// The graph of a store (behaviour 1).
#[derive(Debug, Clone)]
pub struct Graph<'a> {
    /// The nodes, in the order of `Loaded::tickets`.
    pub nodes: Vec<Node<'a>>,
    /// Each cycle through its smallest id, as indices with the first again at the end (behaviour 3).
    pub cycles: Vec<Vec<usize>>,
    /// The ready set in its order (behaviour 6).
    pub ready: Vec<usize>,
    /// The critical path from the item to do first (behaviour 7).
    pub critical_path: Vec<usize>,
    /// The time the references were judged at (`SPEC-0373` behaviour 4).
    pub now: u64,
    index: BTreeMap<&'a str, usize>,
}

impl<'a> Graph<'a> {
    /// Reads the graph of `loaded` (behaviours 1–7, 10) without a snapshot of the portfolio:
    /// every reference to another project reads `not_read` and blocks (`SPEC-0373` behaviour 6).
    pub fn build(loaded: &'a Loaded) -> Self {
        Self::build_across(loaded, None, 0)
    }

    /// Reads the graph of `loaded`, resolving references to other projects in `across` and
    /// judging them at `now` (`SPEC-0373` behaviours 4–7, 9).
    pub fn build_across(loaded: &'a Loaded, across: Option<&Across>, now: u64) -> Self {
        let tickets = &loaded.tickets;
        let index: BTreeMap<&str, usize> = tickets
            .iter()
            .enumerate()
            .map(|(i, t)| (t.item.id.as_str(), i))
            .collect();
        let n = tickets.len();
        let deps: Vec<Vec<usize>> = tickets
            .iter()
            .map(|t| {
                t.item
                    .depends_on
                    .iter()
                    .filter_map(|d| index.get(d.as_str()).copied())
                    .collect()
            })
            .collect();
        let mut blocks = vec![Vec::new(); n];
        for (i, ds) in deps.iter().enumerate() {
            for &d in ds {
                blocks[d].push(i);
            }
        }
        let sort_ids =
            |v: &mut Vec<usize>| v.sort_by(|a, b| tickets[*a].item.id.cmp(&tickets[*b].item.id));
        for b in &mut blocks {
            sort_ids(b);
        }

        // Strongly connected components (Kosaraju, without recursion).
        let mut order = Vec::with_capacity(n);
        let mut seen = vec![false; n];
        for s in 0..n {
            if seen[s] {
                continue;
            }
            seen[s] = true;
            let mut stack = vec![(s, 0usize)];
            while let Some((v, k)) = stack.pop() {
                if let Some(&w) = deps[v].get(k) {
                    stack.push((v, k + 1));
                    if !seen[w] {
                        seen[w] = true;
                        stack.push((w, 0));
                    }
                } else {
                    order.push(v);
                }
            }
        }
        let mut comp = vec![usize::MAX; n];
        let mut comps: Vec<Vec<usize>> = Vec::new();
        for &s in order.iter().rev() {
            if comp[s] != usize::MAX {
                continue;
            }
            let c = comps.len();
            let mut members = vec![s];
            comp[s] = c;
            let mut stack = vec![s];
            while let Some(v) = stack.pop() {
                for &w in &blocks[v] {
                    if comp[w] == usize::MAX {
                        comp[w] = c;
                        members.push(w);
                        stack.push(w);
                    }
                }
            }
            comps.push(members);
        }
        let mut cycles: Vec<Vec<usize>> = comps
            .iter()
            .filter(|m| m.len() > 1 || deps[m[0]].contains(&m[0]))
            .filter_map(|m| {
                let inside: BTreeSet<usize> = m.iter().copied().collect();
                let mut m = m.clone();
                sort_ids(&mut m);
                shortest_cycle(&m[0], |&v| {
                    let mut next: Vec<usize> = deps[v]
                        .iter()
                        .copied()
                        .filter(|w| inside.contains(w))
                        .collect();
                    sort_ids(&mut next);
                    next
                })
            })
            .collect();
        cycles.sort_by(|a, b| tickets[a[0]].item.id.cmp(&tickets[b[0]].item.id));
        let mut cycle_of = vec![None; n];
        for (c, p) in cycles.iter().enumerate() {
            for &v in &comps[comp[p[0]]] {
                cycle_of[v] = Some(c);
            }
        }

        // Remaining depth over unfinished items outside cycles (a DAG): dependencies first.
        let live = |i: usize| unfinished(tickets[i].item.state) && cycle_of[i].is_none();
        let mut depth: Vec<Option<usize>> = vec![None; n];
        let mut pending: Vec<usize> = (0..n)
            .map(|i| deps[i].iter().filter(|&&d| live(d)).count())
            .collect();
        let mut queue: VecDeque<usize> = (0..n).filter(|&i| live(i) && pending[i] == 0).collect();
        while let Some(v) = queue.pop_front() {
            let below = deps[v]
                .iter()
                .filter(|&&d| live(d))
                .filter_map(|&d| depth[d])
                .max()
                .unwrap_or(0);
            depth[v] = Some(below + 1);
            for &w in &blocks[v] {
                if live(w) {
                    pending[w] -= 1;
                    if pending[w] == 0 {
                        queue.push_back(w);
                    }
                }
            }
        }

        // Unfinished items that depend on each one, directly or indirectly.
        let unblocks: Vec<usize> = (0..n)
            .map(|s| {
                let mut seen = BTreeSet::new();
                let mut stack = blocks[s].clone();
                while let Some(v) = stack.pop() {
                    if v != s && seen.insert(v) {
                        stack.extend(blocks[v].iter().copied());
                    }
                }
                seen.iter()
                    .filter(|&&v| unfinished(tickets[v].item.state))
                    .count()
            })
            .collect();

        // A cycle through another project passes a reference of this store (SPEC-0373).
        let any_references = tickets
            .iter()
            .any(|t| t.item.depends_on.iter().any(|d| across::is_reference(d)));
        let nodes: Vec<Node> = tickets
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let mut open: Vec<usize> = deps[i]
                    .iter()
                    .copied()
                    .filter(|&d| tickets[d].item.state != State::Done)
                    .collect();
                sort_ids(&mut open);
                let missing: Vec<String> = t
                    .item
                    .depends_on
                    .iter()
                    .filter(|d| !index.contains_key(d.as_str()) && !across::is_reference(d))
                    .cloned()
                    .collect();
                let references: Vec<(Reference, Reading)> = across::references(&t.item)
                    .into_iter()
                    .map(|r| {
                        let reading = across::reading(across, &r);
                        (r, reading)
                    })
                    .collect();
                let open_references: Vec<usize> = (0..references.len())
                    .filter(|&k| !references[k].1.satisfied(now))
                    .collect();
                let cross_cycle = match across {
                    Some(a) if any_references && cycle_of[i].is_none() => {
                        a.cycle_through(loaded, &t.item)
                    }
                    _ => None,
                };
                let stored = t.item.state;
                let graph_state = if !stored.is_open() {
                    stored
                } else if cycle_of[i].is_some()
                    || cross_cycle.is_some()
                    || !open.is_empty()
                    || !missing.is_empty()
                    || !open_references.is_empty()
                {
                    State::Blocked
                } else {
                    stored
                };
                Node {
                    ticket: t,
                    graph_state,
                    open,
                    missing,
                    references,
                    open_references,
                    cross_cycle,
                    blocks: blocks[i].clone(),
                    cycle: cycle_of[i],
                    depth: depth[i],
                    unblocks: unblocks[i],
                    dependencies_verified: dependencies_verified(&t.item, &t.events),
                }
            })
            .collect();

        let mut graph = Graph {
            nodes,
            cycles,
            ready: Vec::new(),
            critical_path: Vec::new(),
            now,
            index,
        };
        let mut ready: Vec<usize> = (0..n)
            .filter(|&i| graph.nodes[i].graph_state == State::Ready)
            .collect();
        ready.sort_by_key(|&i| graph.order(i));
        graph.ready = ready;

        // The critical path: from the deepest item down along the deepest dependency.
        let top = (0..n)
            .filter(|&i| graph.nodes[i].depth.is_some())
            .min_by_key(|&i| (Reverse(graph.nodes[i].depth), graph.order(i)));
        let mut path = Vec::new();
        let mut at = top;
        while let Some(v) = at {
            path.push(v);
            let want = graph.nodes[v].depth.unwrap_or(1).saturating_sub(1);
            at = deps[v]
                .iter()
                .copied()
                .filter(|&d| want > 0 && graph.nodes[d].depth == Some(want))
                .min_by_key(|&d| graph.order(d));
        }
        path.reverse();
        graph.critical_path = path;
        graph
    }

    /// The order of behaviour 6: priority, items unblocked, creation, id.
    fn order(&self, i: usize) -> (Reverse<Priority>, Reverse<usize>, u64, &str) {
        let n = &self.nodes[i];
        let item = &n.ticket.item;
        (
            Reverse(item.priority),
            Reverse(n.unblocks),
            item.created,
            item.id.as_str(),
        )
    }

    /// The index of the item with this id.
    pub fn position(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    /// Why the item `i` is blocked, in the fixed order of behaviour 8; empty when it is not.
    pub fn why_blocked(&self, i: usize) -> Vec<Reason> {
        let n = &self.nodes[i];
        let mut out = Vec::new();
        if !n.ticket.item.state.is_open() {
            return out;
        }
        if let Some(c) = n.cycle {
            out.push(Reason::Cycle(self.cycles[c].clone()));
        }
        if let Some(c) = &n.cross_cycle {
            out.push(Reason::CrossCycle(c.clone()));
        }
        let mut open = n.open.clone();
        open.sort_by(|a, b| self.nodes[*a].ticket.key.cmp(&self.nodes[*b].ticket.key));
        out.extend(open.into_iter().map(Reason::Dependency));
        out.extend(n.missing.iter().cloned().map(Reason::Missing));
        out.extend(n.open_references.iter().map(|&k| {
            let (r, reading) = &n.references[k];
            Reason::Reference(r.text(), reading.clone())
        }));
        if n.ticket.item.state == State::Blocked {
            out.push(Reason::StoredBlocked);
        }
        out
    }

    /// The root blockers of the item `i` (behaviour 8): what to work on first to unblock it.
    pub fn root_blockers(&self, i: usize) -> Vec<Root> {
        let mut roots: BTreeSet<usize> = BTreeSet::new();
        let mut missing: BTreeSet<String> = BTreeSet::new();
        let mut references: BTreeSet<String> = BTreeSet::new();
        let refs_of = |n: &Node| -> Vec<String> {
            n.open_references
                .iter()
                .map(|&k| n.references[k].0.text())
                .collect()
        };
        let mut seen: BTreeSet<usize> = BTreeSet::from([i]);
        let mut stack: Vec<usize> = Vec::new();
        let start = &self.nodes[i];
        stack.extend(start.open.iter().copied());
        missing.extend(start.missing.iter().cloned());
        references.extend(refs_of(start));
        while let Some(v) = stack.pop() {
            if !seen.insert(v) {
                continue;
            }
            let n = &self.nodes[v];
            if matches!(n.ticket.item.state, State::Cancelled | State::Failed) {
                roots.insert(v);
                continue;
            }
            missing.extend(n.missing.iter().cloned());
            references.extend(refs_of(n));
            if n.open.is_empty() && n.missing.is_empty() && n.open_references.is_empty() {
                roots.insert(v);
            } else {
                stack.extend(n.open.iter().copied());
            }
        }
        let mut items: Vec<usize> = roots.into_iter().collect();
        items.sort_by_key(|&v| self.order(v));
        items
            .into_iter()
            .map(Root::Item)
            .chain(missing.into_iter().map(Root::Missing))
            .chain(references.into_iter().map(Root::Reference))
            .collect()
    }
}
