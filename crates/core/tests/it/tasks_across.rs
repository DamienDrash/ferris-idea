//! SPEC-0373 AK-1 to AK-6: tasks and dependencies across projects — references resolved only
//! through the person's portfolio, read-only snapshots that go stale, the start guard, failing
//! closed on what cannot be read, cycles across stores, replay and the limits.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ferris_idea_core::cockpit_settings::{cockpit_file, save_portfolio};
use ferris_idea_core::tickets::across::{Across, Reading, Reference, STALE_AFTER};
use ferris_idea_core::tickets::graph::{Graph, Reason, Root, replay};
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, NewItem, State, Store, item_toml, workspace_store,
};

const NOW: u64 = 1_795_000_000;

/// A person's settings folder with a portfolio of the projects `alpha` and `beta`.
struct World {
    dir: PathBuf,
    grant: PathBuf,
    alpha: PathBuf,
    beta: PathBuf,
}

impl World {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-across-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (alpha, beta) = (dir.join("projects/alpha"), dir.join("projects/beta"));
        std::fs::create_dir_all(&alpha).unwrap();
        std::fs::create_dir_all(&beta).unwrap();
        std::fs::create_dir_all(dir.join("settings")).unwrap();
        let grant = dir.join("settings/agent-permissions.toml");
        save_portfolio(&cockpit_file(&grant), &[alpha.clone(), beta.clone()]).unwrap();
        World {
            dir,
            grant,
            alpha,
            beta,
        }
    }

    /// The store of `root` without a snapshot.
    fn plain(&self, root: &Path) -> Store {
        workspace_store(&self.grant, root).0
    }

    /// The store of `root` with a snapshot taken at `at`.
    fn across(&self, root: &Path, at: u64) -> Store {
        self.plain(root)
            .with_across(Arc::new(Across::read(&self.grant, root, at)))
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn person() -> Actor {
    Actor::person("ada")
}

fn add(store: &Store, title: &str) -> String {
    let loaded = store.load();
    let plan = store
        .plan_create(&loaded, NewItem::new(Kind::Task, title), &person(), NOW)
        .unwrap();
    store.apply(&plan, false).unwrap();
    plan.item.id
}

fn change(store: &Store, id: &str, c: ItemChange, actor: &Actor, at: u64) -> Result<(), String> {
    let loaded = store.load();
    let plan = store.plan_update(&loaded, id, c, actor, at)?;
    store.apply(&plan, !plan.approval_needed.is_empty())
}

fn depend(store: &Store, id: &str, on: &str, at: u64) -> Result<(), String> {
    let c = ItemChange {
        add_depends_on: vec![on.to_owned()],
        ..Default::default()
    };
    change(store, id, c, &person(), at)
}

fn to(store: &Store, id: &str, state: State, at: u64) -> Result<(), String> {
    let c = ItemChange {
        state: Some(state),
        ..Default::default()
    };
    change(store, id, c, &person(), at)
}

fn key(store: &Store, id: &str) -> String {
    store.load().resolve(id).unwrap().key.clone()
}

fn deps(store: &Store, id: &str) -> Vec<String> {
    let loaded = store.load();
    let t = loaded.resolve(id).unwrap();
    t.item.depends_on.iter().cloned().collect()
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            if e.path().is_dir() {
                stack.push(e.path());
            } else {
                out.insert(e.path(), std::fs::read(e.path()).unwrap());
            }
        }
    }
    out
}

/// The reading of item `id`'s only reference in a graph built with a snapshot at `at`.
fn reading_of(store: &Store, id: &str, at: u64) -> (State, Vec<Reason>) {
    let loaded = store.load();
    let g = Graph::build_across(&loaded, store.across(), at);
    let i = g.position(id).unwrap();
    (g.nodes[i].graph_state, g.why_blocked(i))
}

/// AK-1: a reference is stored by id and resolved only through the portfolio; everything else
/// is refused naming why, and reading the other project writes nothing there.
#[test]
fn references_resolve_only_through_the_portfolio() {
    let w = World::new("resolve");
    let beta = w.plain(&w.beta);
    let b = add(&beta, "release the library");
    let bkey = key(&beta, &b);
    let alpha = w.across(&w.alpha, NOW);
    let a = add(&alpha, "use the release");
    let a2 = add(&alpha, "other");
    let before = snapshot(&w.beta);
    let beta_store = snapshot(beta.root());

    depend(&alpha, &a, &format!("beta:{bkey}"), NOW).unwrap();
    assert_eq!(deps(&alpha, &a), [format!("beta:{b}")]);

    for (on, says) in [
        (
            format!("gamma:{bkey}"),
            "no project of the portfolio has this name",
        ),
        (format!("alpha:{}", key(&alpha, &a2)), "own project"),
        (format!("../beta:{bkey}"), "is no project name"),
        ("beta:T-ZZZZZZ".to_owned(), "no item with the key"),
    ] {
        let err = depend(&alpha, &a2, &on, NOW).unwrap_err();
        assert!(err.contains(says), "{on}: {err}");
    }
    let err = depend(&w.plain(&w.alpha), &a2, &format!("beta:{bkey}"), NOW).unwrap_err();
    assert!(err.contains("was not read"), "{err}");
    // A stored reference written by hand into a project file is checked the same way.
    let err = depend(&alpha, &a2, &format!("gamma:{b}"), NOW).unwrap_err();
    assert!(err.contains("no project of the portfolio"), "{err}");

    // A second folder named `beta` makes the name ambiguous.
    let other = w.dir.join("elsewhere/beta");
    std::fs::create_dir_all(&other).unwrap();
    save_portfolio(
        &cockpit_file(&w.grant),
        &[w.alpha.clone(), w.beta.clone(), other],
    )
    .unwrap();
    let err = depend(&w.across(&w.alpha, NOW), &a2, &format!("beta:{bkey}"), NOW).unwrap_err();
    assert!(err.contains("2 projects of the portfolio"), "{err}");

    assert_eq!(snapshot(&w.beta), before, "nothing written in the project");
    assert_eq!(
        snapshot(beta.root()),
        beta_store,
        "nothing written in its store"
    );
}

/// AK-2: an item waits until the referenced item is done, verified and read recently.
#[test]
fn the_guard_waits_for_the_other_project() {
    let w = World::new("guard");
    let beta = w.plain(&w.beta);
    let b = add(&beta, "B");
    let cancelled = add(&beta, "cancelled");
    let edited = add(&beta, "done by hand");
    to(&beta, &cancelled, State::Cancelled, NOW).unwrap();
    // `done` written into item.toml without the history reaching it.
    let loaded = beta.load();
    let mut item = loaded.resolve(&edited).unwrap().item.clone();
    item.state = State::Done;
    let file = beta.root().join("items").join(&edited).join("item.toml");
    std::fs::write(&file, item_toml(&item)).unwrap();

    let alpha = w.across(&w.alpha, NOW);
    let a = add(&alpha, "A");
    let on_cancelled = add(&alpha, "A2");
    let on_edited = add(&alpha, "A3");
    depend(&alpha, &a, &format!("beta:{b}"), NOW).unwrap();
    depend(&alpha, &on_cancelled, &format!("beta:{cancelled}"), NOW).unwrap();
    depend(&alpha, &on_edited, &format!("beta:{edited}"), NOW).unwrap();
    for id in [&a, &on_cancelled, &on_edited] {
        to(&alpha, id, State::Ready, NOW).unwrap();
        let (state, reasons) = reading_of(&alpha, id, NOW);
        assert_eq!(state, State::Blocked, "{reasons:?}");
        assert!(
            matches!(&reasons[..], [Reason::Reference(_, Reading::Found(_))]),
            "{reasons:?}"
        );
        let err = to(&alpha, id, State::InProgress, NOW).unwrap_err();
        assert!(err.contains("beta:") && err.contains("SPEC-0359"), "{err}");
    }
    let loaded = alpha.load();
    let g = Graph::build_across(&loaded, alpha.across(), NOW);
    assert!(g.ready.is_empty(), "nothing waiting is ready");
    let err = to(&alpha, &on_edited, State::InProgress, NOW).unwrap_err();
    assert!(err.contains("history does not reach"), "{err}");

    for s in [
        State::Ready,
        State::InProgress,
        State::InReview,
        State::Done,
    ] {
        to(&beta, &b, s, NOW).unwrap();
    }
    // The snapshot taken before the item was done still says so; a fresh one sees it done.
    let err = to(&alpha, &a, State::InProgress, NOW).unwrap_err();
    assert!(
        err.contains(&format!("beta:{} (proposed)", key(&beta, &b))),
        "{err}"
    );
    let later = NOW + STALE_AFTER + 1;
    let stale = w.across(&w.alpha, NOW);
    let err = to(&stale, &a, State::InProgress, later).unwrap_err();
    assert!(err.contains("read again"), "{err}");
    let (state, reasons) = reading_of(&stale, &a, later);
    assert_eq!(state, State::Blocked, "{reasons:?}");
    let fresh = w.across(&w.alpha, later);
    assert_eq!(reading_of(&fresh, &a, later), (State::Ready, vec![]));
    to(&fresh, &a, State::InProgress, later).unwrap();
}

/// AK-3: a damaged or misplaced portfolio, a folder that is gone and no snapshot all block.
#[test]
fn what_cannot_be_read_blocks() {
    let w = World::new("closed");
    let beta = w.plain(&w.beta);
    let b = add(&beta, "B");
    for s in [
        State::Ready,
        State::InProgress,
        State::InReview,
        State::Done,
    ] {
        to(&beta, &b, s, NOW).unwrap();
    }
    let alpha = w.across(&w.alpha, NOW);
    let a = add(&alpha, "A");
    depend(&alpha, &a, &format!("beta:{b}"), NOW).unwrap();
    to(&alpha, &a, State::Ready, NOW).unwrap();
    assert_eq!(
        reading_of(&alpha, &a, NOW).0,
        State::Ready,
        "done and fresh"
    );

    let r = Reference::parse(&format!("beta:{b}")).unwrap();
    // No snapshot: not read.
    let plain = w.plain(&w.alpha);
    assert!(matches!(
        &reading_of(&plain, &a, NOW).1[..],
        [Reason::Reference(_, Reading::NotRead)]
    ));
    let err = to(&plain, &a, State::InProgress, NOW).unwrap_err();
    assert!(err.contains("not read"), "{err}");
    // A portfolio file beside a grant file inside the workspace is ignored.
    let inside = w.alpha.join(".settings/agent-permissions.toml");
    std::fs::create_dir_all(inside.parent().unwrap()).unwrap();
    std::fs::copy(cockpit_file(&w.grant), cockpit_file(&inside)).unwrap();
    let a_inside = Across::read(&inside, &w.alpha, NOW);
    assert!(matches!(a_inside.reading(&r), Reading::NoPortfolio(_)));
    // The project's folder is gone.
    std::fs::rename(&w.beta, w.dir.join("moved")).unwrap();
    let gone = w.across(&w.alpha, NOW);
    assert_eq!(
        gone.across().unwrap().reading(&r),
        Reading::Unreadable("Folder not found".into())
    );
    assert_eq!(reading_of(&gone, &a, NOW).0, State::Blocked);
    std::fs::rename(w.dir.join("moved"), &w.beta).unwrap();
    // A damaged portfolio file.
    std::fs::write(cockpit_file(&w.grant), "portfolio = 5\n").unwrap();
    let damaged = w.across(&w.alpha, NOW);
    assert!(damaged.across().unwrap().problem().is_some());
    let (state, reasons) = reading_of(&damaged, &a, NOW);
    assert_eq!(state, State::Blocked);
    assert!(
        matches!(
            &reasons[..],
            [Reason::Reference(_, Reading::NoPortfolio(_))]
        ),
        "{reasons:?}"
    );
    let loaded = damaged.load();
    let g = Graph::build_across(&loaded, damaged.across(), NOW);
    let i = g.position(&a).unwrap();
    assert_eq!(g.root_blockers(i), [Root::Reference(r.text())]);
}

/// AK-4: a cycle through another project is refused when planned and found when read.
#[test]
fn cycles_across_projects_are_refused_and_found() {
    let w = World::new("cycle");
    let alpha = w.across(&w.alpha, NOW);
    let a = add(&alpha, "A");
    let a2 = add(&alpha, "A2");
    let beta = w.across(&w.beta, NOW);
    let b = add(&beta, "B");
    depend(&beta, &b, &format!("alpha:{}", key(&alpha, &a2)), NOW).unwrap();
    let alpha = w.across(&w.alpha, NOW);
    depend(&alpha, &a, &format!("beta:{b}"), NOW).unwrap();

    let alpha = w.across(&w.alpha, NOW);
    let err = depend(&alpha, &a2, &a, NOW).unwrap_err();
    let (ka, ka2, kb) = (key(&alpha, &a), key(&alpha, &a2), key(&beta, &b));
    assert!(
        err.contains(&format!("{ka2} → {ka} → beta:{kb} → {ka2}")),
        "{err}"
    );
    assert!(deps(&alpha, &a2).is_empty(), "nothing written");

    // The same cycle in the files, as after a merge, blocks the item when read.
    let loaded = alpha.load();
    let mut item = loaded.resolve(&a2).unwrap().item.clone();
    item.depends_on.insert(a.clone());
    let file = alpha.root().join("items").join(&a2).join("item.toml");
    std::fs::write(&file, item_toml(&item)).unwrap();
    let (state, reasons) = reading_of(&w.across(&w.alpha, NOW), &a2, NOW);
    assert_eq!(state, State::Blocked);
    assert_eq!(
        reasons.first(),
        Some(&Reason::CrossCycle(vec![
            ka2.clone(),
            ka.clone(),
            format!("beta:{kb}"),
            ka2
        ]))
    );
}

/// AK-5: references replay like ids, and an agent needs a person to remove a person's one.
#[test]
fn references_replay_and_keep_who_added_them() {
    let w = World::new("replay");
    let beta = w.plain(&w.beta);
    let b1 = add(&beta, "B1");
    let b2 = add(&beta, "B2");
    let alpha = w.across(&w.alpha, NOW);
    let a = add(&alpha, "A");
    let agent = Actor::agent("claude");
    depend(&alpha, &a, &format!("beta:{b1}"), NOW).unwrap();
    let c = ItemChange {
        add_depends_on: vec![format!("beta:{}", key(&beta, &b2))],
        ..Default::default()
    };
    change(&alpha, &a, c, &agent, NOW + 1).unwrap();

    let loaded = alpha.load();
    let t = loaded.resolve(&a).unwrap();
    let r = replay(&t.events);
    assert!(r.dependencies_complete);
    assert_eq!(r.depends_on, t.item.depends_on);
    assert_eq!(r.added_by[&format!("beta:{b2}")], "agent:claude");
    let g = Graph::build_across(&loaded, alpha.across(), NOW);
    assert!(g.nodes[g.position(&a).unwrap()].dependencies_verified);

    let remove = |on: String| ItemChange {
        remove_depends_on: vec![on],
        ..Default::default()
    };
    let plan = alpha
        .plan_update(&loaded, &a, remove(format!("beta:{b1}")), &agent, NOW + 2)
        .unwrap();
    assert_eq!(
        plan.approval_needed,
        [format!(
            "removing the dependency on beta:{b1} added by person:ada"
        )]
    );
    // Removing by key goes through the snapshot to the same reference.
    let own = alpha
        .plan_update(
            &loaded,
            &a,
            remove(format!("beta:{}", key(&beta, &b2))),
            &agent,
            NOW + 2,
        )
        .unwrap();
    assert!(own.approval_needed.is_empty(), "{:?}", own.approval_needed);
    alpha.apply(&own, false).unwrap();
    assert_eq!(deps(&alpha, &a), [format!("beta:{b1}")]);
}

/// AK-6: at most 20 references, none twice; a reference that no longer resolves is kept.
#[test]
fn references_are_limited_and_kept() {
    let w = World::new("limits");
    let beta = w.plain(&w.beta);
    let ids: Vec<String> = (0..21).map(|n| add(&beta, &format!("B{n}"))).collect();
    let alpha = w.across(&w.alpha, NOW);
    let a = add(&alpha, "A");
    let c = ItemChange {
        add_depends_on: ids[..20].iter().map(|b| format!("beta:{b}")).collect(),
        ..Default::default()
    };
    change(&alpha, &a, c, &person(), NOW).unwrap();
    let err = depend(&alpha, &a, &format!("beta:{}", ids[20]), NOW).unwrap_err();
    assert!(err.contains("at most 20 references"), "{err}");
    let err = depend(&alpha, &a, &format!("beta:{}", ids[0]), NOW).unwrap_err();
    assert!(err.contains("already"), "{err}");

    save_portfolio(&cockpit_file(&w.grant), std::slice::from_ref(&w.alpha)).unwrap();
    let alpha = w.across(&w.alpha, NOW);
    let c = ItemChange {
        title: Some("A, renamed".into()),
        ..Default::default()
    };
    change(&alpha, &a, c, &person(), NOW).unwrap();
    assert_eq!(deps(&alpha, &a).len(), 20, "the references are kept");
    let (state, reasons) = reading_of(&alpha, &a, NOW);
    assert_eq!(state, State::Blocked);
    assert_eq!(reasons.len(), 20);
    let loaded = alpha.load();
    let g = Graph::build_across(&loaded, alpha.across(), NOW);
    let n = &g.nodes[g.position(&a).unwrap()];
    assert_eq!(n.open_references.len(), 20);
    assert!(
        n.references
            .iter()
            .all(|(_, r)| *r == Reading::UnknownProject)
    );
}
