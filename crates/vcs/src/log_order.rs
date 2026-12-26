//! The order of the commit log (`SPEC-0086` v13 behaviour 2): newest first, and a commit's children
//! always before it, also where commits share a second or a clock ran backwards.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use gix::ObjectId;

/// Commits read beyond the ones asked for. A child with a wrong clock is found later than its
/// parent; so far beyond, it still takes its place. The number bounds the work: a page never
/// reads the whole of a long history.
pub(crate) const READ_AHEAD: usize = 2_000;

/// A commit as far as its place in the log needs it.
#[derive(Debug, Clone)]
pub(crate) struct Node {
    pub id: ObjectId,
    /// Committer time in seconds.
    pub time: i64,
    pub parents: Vec<ObjectId>,
}

/// `nodes` with every child before its parents, otherwise newest first; at equal times a line of
/// commits stays together, the line of the earlier node first. A commit counts as at least as new
/// as its parents, so a clock that ran behind neither buries a commit nor what stands below it.
pub(crate) fn children_first(nodes: Vec<Node>) -> Vec<Node> {
    let index: HashMap<ObjectId, usize> =
        nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
    // The parents among `nodes`, each once: a commit may name the same parent twice.
    let parents: Vec<Vec<usize>> = nodes
        .iter()
        .map(|n| {
            let mut seen = HashSet::new();
            n.parents
                .iter()
                .filter_map(|p| index.get(p).copied())
                .filter(|p| seen.insert(*p))
                .collect()
        })
        .collect();
    let mut children = vec![0_usize; nodes.len()];
    for p in parents.iter().flatten() {
        children[*p] += 1;
    }

    // Any order with children first; read backwards it meets every parent before its children.
    let mut open = children.clone();
    let mut order: Vec<usize> = (0..nodes.len()).filter(|i| open[*i] == 0).collect();
    let mut next = 0;
    while let Some(&i) = order.get(next) {
        next += 1;
        for &p in &parents[i] {
            open[p] -= 1;
            if open[p] == 0 {
                order.push(p);
            }
        }
    }
    let mut time: Vec<i64> = nodes.iter().map(|n| n.time).collect();
    for &i in order.iter().rev() {
        for &p in &parents[i] {
            time[i] = time[i].max(time[p]);
        }
    }

    // Newest first among the commits whose children are all placed; at equal times the one that
    // became free last, which continues the line just drawn.
    let mut free: BinaryHeap<(i64, usize, Reverse<usize>)> = BinaryHeap::new();
    for i in (0..nodes.len()).filter(|i| children[*i] == 0) {
        free.push((time[i], 0, Reverse(i)));
    }
    let mut turn = 0;
    let mut sorted = Vec::with_capacity(nodes.len());
    while let Some((_, _, Reverse(i))) = free.pop() {
        sorted.push(i);
        turn += 1;
        for &p in &parents[i] {
            children[p] -= 1;
            if children[p] == 0 {
                free.push((time[p], turn, Reverse(p)));
            }
        }
    }
    let mut nodes: Vec<Option<Node>> = nodes.into_iter().map(Some).collect();
    sorted.into_iter().filter_map(|i| nodes[i].take()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes_or_panic(&[n; 20])
    }

    fn node(n: u8, time: i64, parents: &[u8]) -> Node {
        Node {
            id: id(n),
            time,
            parents: parents.iter().map(|p| id(*p)).collect(),
        }
    }

    fn order(nodes: &[Node]) -> Vec<u8> {
        children_first(nodes.to_vec())
            .iter()
            .map(|n| n.id.as_bytes()[0])
            .collect()
    }

    #[test]
    fn times_decide_between_lines() {
        let nodes = [
            node(5, 50, &[4, 3]),
            node(4, 40, &[1]),
            node(3, 30, &[2]),
            node(2, 20, &[1]),
            node(1, 10, &[]),
        ];
        assert_eq!(order(&nodes), [5, 4, 3, 2, 1]);
    }

    #[test]
    fn at_equal_times_children_stand_first_and_lines_stay_together() {
        // Two lines 5-4-1 and 3-2-1, all in one second, handed over parents first.
        let nodes = [
            node(1, 7, &[]),
            node(4, 7, &[1]),
            node(2, 7, &[1]),
            node(5, 7, &[4]),
            node(3, 7, &[2]),
        ];
        assert_eq!(order(&nodes), [5, 4, 3, 2, 1]);
    }

    #[test]
    fn a_clock_that_ran_backwards_moves_nothing_away_from_its_parent() {
        // 9-8 is a line whose clock stood at 1; its parent 2 carries the newest time but one.
        let nodes = [
            node(4, 100, &[3]),
            node(2, 90, &[1]),
            node(3, 80, &[1]),
            node(1, 70, &[]),
            node(8, 1, &[2]),
            node(9, 1, &[8]),
        ];
        assert_eq!(order(&nodes), [4, 9, 8, 2, 3, 1]);
    }

    #[test]
    fn every_pair_is_in_order_whatever_the_times_are() {
        // Each commit has one or two parents among the older ones; the times are scrambled.
        let nodes: Vec<Node> = (0..200_u8)
            .map(|n| {
                let parents: Vec<u8> = match n {
                    0 => vec![],
                    _ => vec![n - 1 - n % 3 % n, n / 2],
                };
                node(n, i64::from(n) * 7919 % 13, &parents)
            })
            .collect();
        let order = order(&nodes);
        assert_eq!(order.len(), nodes.len());
        let place: HashMap<u8, usize> = order.iter().enumerate().map(|(i, n)| (*n, i)).collect();
        for n in &nodes {
            for p in &n.parents {
                assert!(place[&n.id.as_bytes()[0]] < place[&p.as_bytes()[0]]);
            }
        }
    }

    #[test]
    fn a_parent_named_twice_or_not_read_is_no_obstacle() {
        assert_eq!(order(&[node(1, 1, &[]), node(2, 1, &[1, 1, 9])]), [2, 1]);
        assert!(order(&[]).is_empty());
    }
}
