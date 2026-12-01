//! SPEC-0359 AK-1 to AK-7: the task graph over work items — graph states and the ready set,
//! cycles named and found, the start guard, remaining depth and the critical path, why an item is
//! blocked, the replay of the event logs (property style over many seeds) and the confirmation for
//! removing a dependency someone else added.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ferris_idea_core::tickets::graph::{Graph, Reason, Root, dependencies_verified, replay};
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, Loaded, NewItem, Priority, State, Store, StoreKind, item_toml,
};

const NOW: u64 = 1_795_000_000;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-graph-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn person() -> Actor {
    Actor::person("ada")
}

fn store(name: &str) -> Store {
    Store::new(temp(name).join("s"), StoreKind::Private)
}

/// Creates an item that depends on `deps`, created at `NOW + at`, and answers its id.
fn add(store: &Store, title: &str, deps: &[&String], at: u64) -> String {
    let loaded = store.load();
    let mut new = NewItem::new(Kind::Task, title);
    new.depends_on = deps.iter().map(|d| (*d).clone()).collect();
    let plan = store
        .plan_create(&loaded, new, &person(), NOW + at)
        .unwrap();
    store.apply(&plan, false).unwrap();
    plan.item.id
}

fn change(store: &Store, id: &str, c: ItemChange, actor: &Actor) -> Result<(), String> {
    let loaded = store.load();
    let plan = store.plan_update(&loaded, id, c, actor, NOW + 100)?;
    store.apply(&plan, !plan.approval_needed.is_empty())
}

fn to(state: State) -> ItemChange {
    ItemChange {
        state: Some(state),
        ..Default::default()
    }
}

/// Moves an item along the table by a person.
fn walk(store: &Store, id: &str, states: &[State]) {
    for s in states {
        change(store, id, to(*s), &person()).unwrap_or_else(|e| panic!("{s}: {e}"));
    }
}

const DONE: &[State] = &[
    State::Ready,
    State::InProgress,
    State::InReview,
    State::Done,
];

fn key(loaded: &Loaded, id: &str) -> String {
    loaded.resolve(id).unwrap().key.clone()
}

/// Every file below `dir` with its text, to show that reading writes nothing.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, String> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            if e.path().is_dir() {
                stack.push(e.path());
            } else {
                out.insert(e.path(), std::fs::read_to_string(e.path()).unwrap());
            }
        }
    }
    out
}

/// Writes `item.toml` of `id` by hand with these dependencies, as a merge or an editor would.
fn hand_edit_deps(store: &Store, id: &str, deps: &[&String]) {
    let loaded = store.load();
    let mut item = loaded.resolve(id).unwrap().item.clone();
    item.depends_on = deps.iter().map(|d| (*d).clone()).collect();
    std::fs::write(
        store.root().join("items").join(id).join("item.toml"),
        item_toml(&item),
    )
    .unwrap();
}

/// AK-1: graph states, the ready set and its order; reading writes nothing.
#[test]
fn graph_states_and_the_ready_set() {
    let s = store("ready");
    let a = add(&s, "A", &[], 1);
    let x = add(&s, "X", &[], 2);
    let i = add(&s, "I", &[], 3);
    let b = add(&s, "B", &[&a], 4);
    let c = add(&s, "C", &[&b], 5);
    let d = add(&s, "D", &[&x], 6);
    let e = add(&s, "E", &[], 7);
    let f = add(&s, "F", &[], 8);
    walk(&s, &a, DONE);
    walk(&s, &x, &[State::Cancelled]);
    for id in [&i, &b, &c, &d, &e] {
        walk(&s, id, &[State::Ready]);
    }
    change(
        &s,
        &e,
        ItemChange {
            priority: Some(Priority::High),
            ..Default::default()
        },
        &person(),
    )
    .unwrap();

    let before = snapshot(s.root());
    let loaded = s.load();
    let g = Graph::build(&loaded);
    let state = |id: &str| g.nodes[g.position(id).unwrap()].graph_state;
    assert_eq!(state(&a), State::Done);
    assert_eq!(state(&x), State::Cancelled);
    assert_eq!(state(&b), State::Ready, "its only dependency is done");
    assert_eq!(state(&c), State::Blocked, "B is not done");
    assert_eq!(state(&d), State::Blocked, "a cancelled dependency blocks");
    assert_eq!(state(&f), State::Proposed, "proposed is not ready");
    // High priority first, then the item that unblocks C, then by creation.
    let ready: Vec<&str> = g
        .ready
        .iter()
        .map(|&n| g.nodes[n].ticket.item.id.as_str())
        .collect();
    assert_eq!(ready, [e.as_str(), b.as_str(), i.as_str()]);

    // A dependency whose item is gone is missing and blocks.
    std::fs::remove_dir_all(s.root().join("items").join(&b)).unwrap();
    let loaded = s.load();
    let g = Graph::build(&loaded);
    let n = &g.nodes[g.position(&c).unwrap()];
    assert_eq!(n.graph_state, State::Blocked);
    assert_eq!(n.missing, std::slice::from_ref(&b));
    let mut after = before;
    after.retain(|p, _| !p.starts_with(s.root().join("items").join(&b)));
    assert_eq!(snapshot(s.root()), after, "reading wrote nothing");
}

/// AK-2: a cycle is refused naming it; a cycle in the files is found and blocks its items.
#[test]
fn cycles_are_named_and_found() {
    let s = store("cycles");
    let a = add(&s, "A", &[], 1);
    let b = add(&s, "B", &[&a], 2);
    let c = add(&s, "C", &[&b], 3);
    let add_dep = |on: &String| ItemChange {
        add_depends_on: vec![on.clone()],
        ..Default::default()
    };
    let err = change(&s, &a, add_dep(&c), &person()).unwrap_err();
    let loaded = s.load();
    let (ka, kb, kc) = (key(&loaded, &a), key(&loaded, &b), key(&loaded, &c));
    assert!(
        err.contains(&format!(
            "the dependencies would form a cycle: {ka} → {kc} → {kb} → {ka}"
        )),
        "{err}"
    );
    let err = change(&s, &a, add_dep(&a), &person()).unwrap_err();
    assert!(err.contains("itself"), "{err}");

    // As after a merge of two branches that each added one edge.
    hand_edit_deps(&s, &a, &[&c]);
    let loaded = s.load();
    let g = Graph::build(&loaded);
    assert_eq!(g.cycles.len(), 1);
    let ids: Vec<&str> = g.cycles[0]
        .iter()
        .map(|&n| g.nodes[n].ticket.item.id.as_str())
        .collect();
    // A depends on C, C on B, B on A; the cycle starts at the smallest id.
    let mut want = vec![a.as_str(), c.as_str(), b.as_str()];
    let first = (0..3).min_by_key(|&i| want[i]).unwrap();
    want.rotate_left(first);
    want.push(want[0]);
    assert_eq!(ids, want);
    for id in [&a, &b, &c] {
        let n = g.position(id).unwrap();
        assert_eq!(g.nodes[n].graph_state, State::Blocked);
        assert_eq!(g.nodes[n].depth, None);
        assert!(matches!(g.why_blocked(n)[0], Reason::Cycle(_)));
    }
    assert!(g.critical_path.is_empty());
}

/// AK-3: work does not start while a dependency is open.
#[test]
fn work_starts_only_when_dependencies_are_done() {
    let s = store("guard");
    let a = add(&s, "A", &[], 1);
    let b = add(&s, "B", &[&a], 2);
    walk(&s, &b, &[State::Ready]);
    let ka = key(&s.load(), &a);
    let err = change(&s, &b, to(State::InProgress), &person()).unwrap_err();
    assert!(err.contains(&format!("waits for {ka} (proposed)")), "{err}");
    change(
        &s,
        &b,
        ItemChange {
            state: Some(State::Assigned),
            assignee: Some(Some(person())),
            ..Default::default()
        },
        &person(),
    )
    .unwrap();
    walk(&s, &b, &[State::Blocked]);
    // A failed dependency is open too.
    walk(&s, &a, &[State::Ready, State::InProgress, State::Failed]);
    let err = change(&s, &b, to(State::InProgress), &person()).unwrap_err();
    assert!(err.contains(&format!("{ka} (failed)")), "{err}");
    walk(&s, &a, &[State::InProgress, State::InReview, State::Done]);
    walk(&s, &b, &[State::InProgress, State::InReview, State::Done]);
}

/// AK-4: remaining depth and the critical path.
#[test]
fn the_critical_path_is_the_longest_unfinished_chain() {
    let s = store("path");
    let z = add(&s, "Z", &[], 1);
    let a = add(&s, "A", &[], 2);
    let b = add(&s, "B", &[&a], 3);
    let c = add(&s, "C", &[&b], 4);
    let d = add(&s, "D", &[&c, &z], 5);
    let e = add(&s, "E", &[&a], 6);
    walk(&s, &z, DONE);
    let loaded = s.load();
    let g = Graph::build(&loaded);
    let depth = |id: &str| g.nodes[g.position(id).unwrap()].depth;
    assert_eq!(
        [&a, &b, &c, &d, &e, &z].map(|id| depth(id)),
        [Some(1), Some(2), Some(3), Some(4), Some(2), None]
    );
    let path: Vec<&str> = g
        .critical_path
        .iter()
        .map(|&n| g.nodes[n].ticket.item.id.as_str())
        .collect();
    assert_eq!(path, [a.as_str(), b.as_str(), c.as_str(), d.as_str()]);

    // Equal depths: the order of the ready set decides.
    let t = store("path-tie");
    let p = add(&t, "P", &[], 1);
    let q = add(&t, "Q", &[], 2);
    let loaded = t.load();
    let g = Graph::build(&loaded);
    assert_eq!(g.nodes[g.critical_path[0]].ticket.item.id, p, "older first");
    change(
        &t,
        &q,
        ItemChange {
            priority: Some(Priority::Critical),
            ..Default::default()
        },
        &person(),
    )
    .unwrap();
    let loaded = t.load();
    let g = Graph::build(&loaded);
    assert_eq!(
        g.nodes[g.critical_path[0]].ticket.item.id, q,
        "critical first"
    );
}

/// AK-5: every reason in its order, and the root blockers.
#[test]
fn why_an_item_is_blocked() {
    let s = store("why");
    let a = add(&s, "A", &[], 1);
    let b = add(&s, "B", &[&a], 2);
    let x = add(&s, "X", &[], 3);
    let t = add(&s, "T", &[&b, &x], 4);
    walk(&s, &x, &[State::Cancelled]);
    walk(&s, &t, &[State::Blocked]);
    let ghost = "019a0000-0000-7000-8000-000000000000".to_owned();
    hand_edit_deps(&s, &t, &[&b, &x, &ghost]);
    let loaded = s.load();
    let g = Graph::build(&loaded);
    let n = g.position(&t).unwrap();
    let at = |id: &str| g.position(id).unwrap();
    let mut deps = vec![at(&b), at(&x)];
    deps.sort_by_key(|&d| g.nodes[d].ticket.key.clone());
    let mut want: Vec<Reason> = deps.into_iter().map(Reason::Dependency).collect();
    want.push(Reason::Missing(ghost.clone()));
    want.push(Reason::StoredBlocked);
    assert_eq!(g.why_blocked(n), want);
    // A is the first unfinished item of B's chain; X, cancelled, is its own root; then the ghost.
    assert_eq!(
        g.root_blockers(n),
        [Root::Item(at(&a)), Root::Item(at(&x)), Root::Missing(ghost)]
    );
    assert!(!g.nodes[n].dependencies_verified, "edited by hand");
    assert!(g.why_blocked(at(&a)).is_empty());
}

/// A small, fixed random source for the property test.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

type Rebuilt = BTreeMap<String, (Option<State>, Vec<String>, BTreeMap<String, String>)>;

fn rebuilt(loaded: &Loaded) -> Rebuilt {
    loaded
        .tickets
        .iter()
        .map(|t| {
            let r = replay(&t.events);
            (
                t.item.id.clone(),
                (r.state, r.depends_on.into_iter().collect(), r.added_by),
            )
        })
        .collect()
}

/// AK-6 (property): replay rebuilds the graph written through the engine, in any line order.
#[test]
fn replay_rebuilds_the_graph_in_any_line_order() {
    let actors = [person(), Actor::agent("a"), Actor::agent("b")];
    for seed in 1..=40u64 {
        let s = store(&format!("replay-{seed}"));
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut ids: Vec<String> = Vec::new();
        for step in 0..40u64 {
            let loaded = s.load();
            let actor = &actors[rng.below(actors.len())];
            let now = NOW + step;
            let plan = match rng.below(5) {
                0 | 1 if ids.len() < 8 || rng.below(4) == 0 => {
                    let mut new = NewItem::new(Kind::Task, format!("item {step}"));
                    for _ in 0..rng.below(3) {
                        if !ids.is_empty() {
                            new.depends_on.insert(ids[rng.below(ids.len())].clone());
                        }
                    }
                    s.plan_create(&loaded, new, actor, now)
                }
                _ if ids.len() >= 2 => {
                    let id = &ids[rng.below(ids.len())];
                    let on = ids[rng.below(ids.len())].clone();
                    let c = match rng.below(3) {
                        0 => ItemChange {
                            remove_depends_on: vec![on],
                            ..Default::default()
                        },
                        1 => ItemChange {
                            state: Some(State::ALL[rng.below(State::ALL.len())]),
                            ..Default::default()
                        },
                        _ => ItemChange {
                            add_depends_on: vec![on],
                            ..Default::default()
                        },
                    };
                    s.plan_update(&loaded, id, c, actor, now)
                }
                _ => continue,
            };
            // Refusals (cycles, illegal steps, guards) are part of the property: nothing is written.
            let Ok(plan) = plan else { continue };
            s.apply(&plan, true).unwrap();
            if plan.created {
                ids.push(plan.item.id.clone());
            }
        }
        let loaded = s.load();
        for t in &loaded.tickets {
            let r = replay(&t.events);
            assert_eq!(r.depends_on, t.item.depends_on, "seed {seed}");
            assert_eq!(r.state, Some(t.item.state), "seed {seed}");
            assert!(r.dependencies_complete && r.states_complete, "seed {seed}");
            assert!(dependencies_verified(&t.item, &t.events), "seed {seed}");
        }
        let first = rebuilt(&loaded);

        // A union merge keeps lines but not their order.
        for id in &ids {
            let file = s.root().join("items").join(id).join("events.jsonl");
            let mut lines: Vec<String> = std::fs::read_to_string(&file)
                .unwrap()
                .lines()
                .map(str::to_owned)
                .collect();
            for i in (1..lines.len()).rev() {
                lines.swap(i, rng.below(i + 1));
            }
            std::fs::write(&file, lines.join("\n") + "\n").unwrap();
        }
        assert_eq!(
            rebuilt(&s.load()),
            first,
            "seed {seed}: line order changed the graph"
        );

        // An item.toml edited by hand no longer matches its log.
        if ids.len() >= 2 {
            let (one, other) = (&ids[0], &ids[ids.len() - 1]);
            let loaded = s.load();
            let mut deps: Vec<&String> = loaded
                .resolve(other)
                .unwrap()
                .item
                .depends_on
                .iter()
                .collect();
            if deps.contains(&one) {
                deps.retain(|d| *d != one);
            } else {
                deps.push(one);
            }
            hand_edit_deps(&s, other, &deps);
            let loaded = s.load();
            let t = loaded.resolve(other).unwrap();
            assert!(!dependencies_verified(&t.item, &t.events), "seed {seed}");
        }
        let _ = std::fs::remove_dir_all(s.root().parent().unwrap());
    }
}

/// AK-7: an agent removes its own dependency freely, another's only with a person's confirmation.
#[test]
fn removing_someone_elses_dependency_needs_a_person() {
    let s = store("remove");
    let (a1, a2) = (Actor::agent("a"), Actor::agent("b"));
    let t = add(&s, "T", &[], 1);
    let by_person = add(&s, "P", &[], 2);
    let by_a = add(&s, "QA", &[], 3);
    let by_b = add(&s, "QB", &[], 4);
    for (on, actor) in [
        (&by_person, person()),
        (&by_a, a1.clone()),
        (&by_b, a2.clone()),
    ] {
        let loaded = s.load();
        let c = ItemChange {
            add_depends_on: vec![on.clone()],
            ..Default::default()
        };
        let plan = s.plan_update(&loaded, &t, c, &actor, NOW + 10).unwrap();
        assert!(
            plan.approval_needed.is_empty(),
            "{:?}",
            plan.approval_needed
        );
        s.apply(&plan, false).unwrap();
    }
    let remove = |on: &String| ItemChange {
        remove_depends_on: vec![on.clone()],
        ..Default::default()
    };
    let loaded = s.load();
    let own = s
        .plan_update(&loaded, &t, remove(&by_a), &a1, NOW + 20)
        .unwrap();
    assert!(own.approval_needed.is_empty(), "{:?}", own.approval_needed);
    s.apply(&own, false).unwrap();

    for (on, who) in [(&by_person, "person:ada"), (&by_b, "agent:b")] {
        let loaded = s.load();
        let plan = s
            .plan_update(&loaded, &t, remove(on), &a1, NOW + 30)
            .unwrap();
        let k = key(&loaded, on);
        assert_eq!(
            plan.approval_needed,
            [format!("removing the dependency on {k} added by {who}")]
        );
        let err = s.apply(&plan, false).unwrap_err();
        assert!(err.contains("needs a person's confirmation"), "{err}");
        s.apply(&plan, true).unwrap();
    }
    let log =
        std::fs::read_to_string(s.root().join("items").join(&t).join("events.jsonl")).unwrap();
    assert_eq!(
        log.matches("\"approved_by\":\"person:window\"").count(),
        2,
        "{log}"
    );
    assert!(s.load().resolve(&t).unwrap().item.depends_on.is_empty());
}
