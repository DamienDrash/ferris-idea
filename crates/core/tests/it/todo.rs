//! SPEC-0352 v7 AK-36 (core part): the to-do list — rank, due and backlog order, a tick along
//! the shortest legal path with one event per step or nothing for an unmet criterion, done items
//! with Show Closed, and the rank of a new task.

use ferris_idea_core::tickets::planning::Day;
use ferris_idea_core::tickets::todo::{first_rank, path_to_done, tick, todo};
use ferris_idea_core::tickets::{
    Actor, Criterion, Kind, NewItem, Priority, State, Store, StoreKind, Ticket,
};

const NOW: u64 = 1_795_000_000;

fn day(s: &str) -> Day {
    Day::parse(s).unwrap()
}

#[test]
fn ticking_walks_the_table_and_the_list_keeps_its_order() {
    use State::*;
    assert_eq!(path_to_done(Proposed), [Ready, InProgress, InReview, Done]);
    assert_eq!(path_to_done(Blocked), [InProgress, InReview, Done]);
    assert_eq!(
        path_to_done(Cancelled),
        [Proposed, Ready, InProgress, InReview, Done]
    );

    let dir = std::env::temp_dir().join(format!("ferris-idea-todo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::new(dir.join("store"), StoreKind::Private);
    let ada = Actor::person("ada");
    let make = |title: &str, f: &dyn Fn(&mut NewItem)| {
        let loaded = store.load();
        let mut new = NewItem::new(Kind::Task, title);
        f(&mut new);
        let plan = store.plan_create(&loaded, new, &ada, NOW).unwrap();
        store.apply(&plan, false).unwrap();
        plan.item.id
    };
    make("plain", &|_| {});
    make("later", &|n| n.planning.due = Some(day("2026-11-30")));
    make("soon", &|n| n.planning.due = Some(day("2026-11-19")));
    make("ranked", &|n| n.planning.rank = Some("m".into()));
    let checked = make("checked", &|n| {
        n.priority = Priority::Low;
        n.criteria = vec![Criterion {
            text: "reviewed".into(),
            met: false,
        }]
    });
    make("epic", &|n| n.kind = Kind::Epic);
    let today = day("2026-11-20");
    let titles = |show_closed: bool| {
        let loaded = store.load();
        let shown: Vec<&Ticket> = loaded.tickets.iter().collect();
        todo(&shown, today, show_closed)
            .iter()
            .map(|r| (r.ticket.item.title.clone(), r.done, r.due.clone()))
            .collect::<Vec<_>>()
    };
    let rows = titles(false);
    let names: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(names, ["ranked", "soon", "later", "plain", "checked"]);
    assert_eq!(rows[1].2.as_deref(), Some("late by 1 day"));

    // A tick writes one event per step; an unmet criterion refuses before anything is planned.
    let loaded = store.load();
    let soon = loaded
        .tickets
        .iter()
        .find(|t| t.item.title == "soon")
        .unwrap();
    let plans = tick(&store, &loaded, &soon.item.id, &ada, NOW + 10).unwrap();
    assert_eq!(plans.len(), 4);
    for p in &plans {
        store.apply(p, false).unwrap();
    }
    let err = tick(&store, &store.load(), &checked, &ada, NOW + 20).unwrap_err();
    assert!(err.contains("criterion"), "{err}");
    let loaded = store.load();
    let soon = loaded.resolve(&soon.item.id).unwrap();
    assert!(soon.state_verified && soon.item.state == State::Done);
    assert_eq!(soon.events.iter().filter(|e| e.field == "state").count(), 4);

    // Done items show ticked with Show Closed (the store's clock is NOW, 2026-11-18).
    let closed = titles(true);
    assert_eq!(
        closed.last().map(|r| (r.0.as_str(), r.1)),
        Some(("soon", true))
    );

    // A new task is ranked first.
    let loaded = store.load();
    let shown: Vec<&Ticket> = loaded.tickets.iter().collect();
    let r = first_rank(&todo(&shown, today, false)).unwrap();
    assert!(r.as_str() < "m", "{r}");
}
