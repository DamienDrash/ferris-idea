//! SPEC-0352 v7 AK-33 (core part): ranks as a planning field, reordering that changes only the
//! moved item, unranked items above the place ranked first, an exhausted gap re-ranked, rank
//! order on the Kanban board and the backlog, format 2 and an agent's confirmation.

use std::path::PathBuf;

use ferris_idea_core::tickets::board::{self, BoardSettings};
use ferris_idea_core::tickets::plan_boards::backlog_order;
use ferris_idea_core::tickets::planning::PlanningChange;
use ferris_idea_core::tickets::rank::{self, place};
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, NewItem, Priority, State, Store, StoreKind, Ticket, id_from, item_toml,
};

const NOW: u64 = 1_795_000_000;

fn store(name: &str) -> Store {
    let dir = std::env::temp_dir().join(format!("ferris-idea-ranks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Store::new(PathBuf::from(&dir).join("store"), StoreKind::Private)
}

fn create(store: &Store, n: u8, title: &str, priority: Priority) -> String {
    let mut new = NewItem::new(Kind::Task, title);
    new.priority = priority;
    let loaded = store.load();
    let id = id_from(1_795_000_000_000 + u64::from(n), [n; 10]);
    let plan = store
        .plan_create_with_id(&loaded, new, &Actor::person("ada"), NOW + u64::from(n), id)
        .unwrap();
    store.apply(&plan, false).unwrap();
    plan.item.id
}

fn set_rank(store: &Store, id: &str, rank: &str, actor: &Actor) -> Vec<String> {
    let loaded = store.load();
    let change = ItemChange {
        planning: PlanningChange {
            rank: Some(Some(rank.to_owned())),
            ..PlanningChange::default()
        },
        ..ItemChange::default()
    };
    let plan = store
        .plan_update(&loaded, id, change, actor, NOW + 100)
        .unwrap();
    let needed = plan.approval_needed.clone();
    if needed.is_empty() {
        store.apply(&plan, false).unwrap();
    }
    needed
}

fn titles(v: &[&Ticket]) -> Vec<String> {
    v.iter().map(|t| t.item.title.clone()).collect()
}

/// Applies the ranks of a reordering as the person and answers the column in rank order.
fn reorder(store: &Store, moved: &str, index: usize) -> (usize, Vec<String>) {
    let loaded = store.load();
    let mut shown: Vec<&Ticket> = loaded.tickets.iter().collect();
    shown.sort_by(|a, b| backlog_order(a, b));
    let t = loaded
        .tickets
        .iter()
        .find(|t| t.item.title == moved)
        .unwrap();
    let changes = place(&shown, t, index);
    for (id, r) in &changes {
        assert!(set_rank(store, id, r, &Actor::person("ada")).is_empty());
    }
    let loaded = store.load();
    let mut shown: Vec<&Ticket> = loaded.tickets.iter().collect();
    shown.sort_by(|a, b| backlog_order(a, b));
    (changes.len(), titles(&shown))
}

#[test]
fn ranks_order_by_hand_and_change_only_what_moved() {
    let s = store("order");
    for (n, (title, p)) in [
        ("a", Priority::Normal),
        ("b", Priority::High),
        ("c", Priority::Normal),
        ("d", Priority::Low),
    ]
    .into_iter()
    .enumerate()
    {
        create(&s, n as u8 + 1, title, p);
    }
    // Without ranks the backlog order holds: priority, then age.
    let (_, order) = reorder(&s, "b", 0);
    assert_eq!(
        order,
        ["b", "a", "c", "d"],
        "moving to its own place ranks it"
    );
    // d to the top: nothing above it is unranked, so only d changes.
    let (n, order) = reorder(&s, "d", 0);
    assert_eq!(
        (n, order.clone()),
        (1, vec!["d".into(), "b".into(), "a".into(), "c".into()])
    );
    // c below a: a is unranked above the place, so a is ranked first, then c.
    let (n, order) = reorder(&s, "c", 3);
    assert_eq!(
        (n, order),
        (2, vec!["d".into(), "b".into(), "a".into(), "c".into()])
    );
    // a to the bottom, between nothing: only a changes.
    let (n, order) = reorder(&s, "a", 3);
    assert_eq!(
        (n, order),
        (1, vec!["d".into(), "b".into(), "c".into(), "a".into()])
    );

    // A rank is written in format 2 and read back.
    let loaded = s.load();
    let d = loaded.tickets.iter().find(|t| t.item.title == "d").unwrap();
    let text = item_toml(&d.item);
    assert!(
        text.contains("format = 2") && text.contains("rank = \""),
        "{text}"
    );

    // The Kanban column shows ranked cards first.
    let shown: Vec<&Ticket> = loaded.tickets.iter().collect();
    let b = board::board(&loaded.tickets, &shown, false, &BoardSettings::default());
    let col = &b.columns[0];
    assert_eq!(titles(&col.cards), ["d", "b", "c", "a"]);

    // Bad ranks are refused naming the field; an agent's rank needs a person's confirmation.
    let loaded = s.load();
    let bad = ItemChange {
        planning: PlanningChange {
            rank: Some(Some("a0".into())),
            ..PlanningChange::default()
        },
        ..ItemChange::default()
    };
    let err = s
        .plan_update(&loaded, &d.item.id, bad, &Actor::person("ada"), NOW + 200)
        .unwrap_err();
    assert!(err.contains("rank"), "{err}");
    let needed = set_rank(&s, &d.item.id, "zz", &Actor::agent("bot"));
    assert!(needed.iter().any(|n| n.contains("rank")), "{needed:?}");
}

#[test]
fn an_exhausted_gap_reranks_the_column() {
    let s = store("exhausted");
    let a = create(&s, 1, "a", Priority::Normal);
    let b = create(&s, 2, "b", Priority::Normal);
    create(&s, 3, "c", Priority::Normal);
    let tight = "1".repeat(rank::RANK_MAX - 1) + "1";
    let next = "1".repeat(rank::RANK_MAX - 1) + "2";
    set_rank(&s, &a, &tight, &Actor::person("ada"));
    set_rank(&s, &b, &next, &Actor::person("ada"));
    let (n, order) = reorder(&s, "c", 1);
    assert_eq!(order, ["a", "c", "b"]);
    assert_eq!(n, 3, "every ranked item gets an evenly spaced rank");
    let loaded = s.load();
    for t in &loaded.tickets {
        let r = t.item.planning.rank.as_deref().unwrap();
        rank::check(r).unwrap();
        assert!(r.len() < 4, "{r}");
    }
}

/// Applies a change as the person.
fn change(store: &Store, id: &str, change: ItemChange) {
    let loaded = store.load();
    let plan = store
        .plan_update(&loaded, id, change, &Actor::person("ada"), NOW + 300)
        .unwrap();
    store.apply(&plan, false).unwrap();
}

/// v7 behaviour 96: a card dropped on a card of another column moves there and is ranked above
/// that card, the unranked cards above it first; in another lane it only moves; in its own column
/// it only gets a rank.
#[test]
fn a_drop_on_a_card_of_another_column_moves_and_ranks() {
    let s = store("drop");
    let a = create(&s, 1, "a", Priority::Normal);
    let b = create(&s, 2, "b", Priority::Normal);
    let x = create(&s, 3, "x", Priority::Normal);
    let y = create(&s, 4, "y", Priority::Normal);
    for id in [&x, &y] {
        let ready = ItemChange {
            state: Some(State::Ready),
            ..ItemChange::default()
        };
        change(&s, id, ready);
    }
    let settings = BoardSettings::default();
    let loaded = s.load();
    let shown: Vec<&Ticket> = loaded.tickets.iter().collect();
    let b0 = board::board(&loaded.tickets, &shown, false, &settings);
    let ready_titles = |b: &board::Board| {
        let col = b.columns.iter().find(|c| c.state == State::Ready).unwrap();
        titles(&col.cards)
    };
    let before = ready_titles(&b0);
    let onto = if before[0] == "x" { &y } else { &x };
    let drop = b0.drop_on_card(&a, onto).unwrap();
    assert_eq!(drop.to, Some(State::Ready));
    assert_eq!(
        drop.ranks.len(),
        2,
        "the unranked card above is ranked first"
    );
    assert_eq!(b0.drop_on_card(&a, &a), None);
    assert_eq!(
        b0.drop_on_card(&a, &b).unwrap().to,
        None,
        "own column: rank only"
    );

    // The move first, then the ranks: a stands between the two ready cards.
    let ready = ItemChange {
        state: Some(State::Ready),
        ..ItemChange::default()
    };
    change(&s, &a, ready);
    for (id, r) in &drop.ranks {
        assert!(set_rank(&s, id, r, &Actor::person("ada")).is_empty());
    }
    let loaded = s.load();
    let shown: Vec<&Ticket> = loaded.tickets.iter().collect();
    let b1 = board::board(&loaded.tickets, &shown, false, &settings);
    assert_eq!(
        ready_titles(&b1),
        [before[0].as_str(), "a", before[1].as_str()]
    );

    // In another lane the drop only moves the card.
    let bug = ItemChange {
        kind: Some(Kind::Bug),
        ..ItemChange::default()
    };
    change(&s, &b, bug);
    let lanes = BoardSettings {
        lanes: board::Lanes::Kind,
        ..BoardSettings::default()
    };
    let loaded = s.load();
    let shown: Vec<&Ticket> = loaded.tickets.iter().collect();
    let b2 = board::board(&loaded.tickets, &shown, false, &lanes);
    let drop = b2.drop_on_card(&b, &x).unwrap();
    assert_eq!((drop.to, drop.ranks.len()), (Some(State::Ready), 0));
}
