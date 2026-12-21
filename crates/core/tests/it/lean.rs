//! SPEC-0352 v7 AK-35 (core part): the Lean board — the cockpit's flow numbers for the period, the
//! value stream's mean days per state and its efficiency, cycle times, and Kaizen.

use ferris_idea_core::tickets::flow;
use ferris_idea_core::tickets::lean::lean;
use ferris_idea_core::tickets::planning::Day;
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, NewItem, State, Store, StoreKind, Ticket, id_from,
};

fn day(s: &str) -> Day {
    Day::parse(s).unwrap()
}

fn at(s: &str) -> u64 {
    u64::try_from(day(s).0 * 86_400 + 43_200).unwrap()
}

#[test]
fn the_lean_board_counts_as_the_cockpit_and_draws_the_value_stream() {
    let dir = std::env::temp_dir().join(format!("ferris-idea-lean-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::new(dir.join("store"), StoreKind::Private);
    let ada = Actor::person("ada");
    let mut n = 0u8;
    let mut item = |kind: Kind, title: &str, on: &str, steps: &[(&str, &[State])]| {
        n += 1;
        let loaded = store.load();
        let id = id_from(1_795_000_000_000 + u64::from(n), [n; 10]);
        let plan = store
            .plan_create_with_id(&loaded, NewItem::new(kind, title), &ada, at(on), id)
            .unwrap();
        store.apply(&plan, false).unwrap();
        for (on, states) in steps {
            for s in *states {
                let loaded = store.load();
                let change = ItemChange {
                    state: Some(*s),
                    ..ItemChange::default()
                };
                let p = store
                    .plan_update(&loaded, &plan.item.id, change, &ada, at(on))
                    .unwrap();
                store.apply(&p, false).unwrap();
            }
        }
    };
    use State::*;
    item(
        Kind::Task,
        "a",
        "2026-11-01",
        &[
            ("2026-11-02", &[Ready]),
            ("2026-11-04", &[InProgress]),
            ("2026-11-06", &[InReview]),
            ("2026-11-07", &[Done]),
        ],
    );
    item(
        Kind::Task,
        "b",
        "2026-11-03",
        &[
            ("2026-11-05", &[Ready, InProgress]),
            ("2026-11-08", &[InReview, Done]),
        ],
    );
    item(
        Kind::Improvement,
        "c",
        "2026-11-05",
        &[("2026-11-06", &[Ready, InProgress])],
    );
    item(Kind::Improvement, "d", "2026-11-05", &[]);

    let loaded = store.load();
    let shown: Vec<&Ticket> = loaded.tickets.iter().collect();
    let today = day("2026-11-10");
    let l = lean(&shown, today, 14);
    let end = today.end_secs() - 1;
    assert_eq!(l.flow, flow::flow(&loaded.tickets, end - 14 * 86_400, end));
    assert_eq!(l.flow.throughput, 2);

    let means: Vec<(State, f64, &str)> = l
        .value_stream
        .iter()
        .map(|s| (s.state, s.mean_days, s.kind))
        .collect();
    assert_eq!(
        means,
        [
            (Proposed, 1.5, "wait"),
            (Ready, 1.0, "wait"),
            (Assigned, 0.0, "wait"),
            (InProgress, 2.5, "work"),
            (InReview, 0.5, "work"),
            (Blocked, 0.0, "wait"),
        ]
    );
    assert_eq!(l.efficiency, Some(54.55));
    let cycles: Vec<(String, f64)> = l
        .cycle_times
        .iter()
        .map(|c| (c.ticket.item.title.clone(), c.days))
        .collect();
    assert_eq!(cycles, [("a".to_owned(), 3.0), ("b".to_owned(), 3.0)]);
    assert_eq!(
        (l.cycle_p50, l.cycle_p85, l.lead_p85),
        (None, None, None),
        "fewer than 3"
    );

    let kaizen: Vec<(&str, Vec<String>)> = l
        .kaizen
        .iter()
        .map(|(name, v)| (*name, v.iter().map(|t| t.item.title.clone()).collect()))
        .collect();
    assert_eq!(
        kaizen,
        [
            ("To do", vec!["d".to_owned()]),
            ("Doing", vec!["c".to_owned()]),
            ("Done", vec![])
        ]
    );

    // The export: the four parts as tables (behaviour 116).
    let tables = ferris_idea_core::tickets::export::lean_tables(&l);
    let names: Vec<&str> = tables.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Flow", "Value stream", "Cycle times", "Kaizen"]);
    assert_eq!(tables[0].rows[0], ["throughput", "2"]);
    assert_eq!(tables[1].rows[3], ["in_progress", "work", "2.50"]);
    assert_eq!(tables[2].rows.len(), 2);
    assert_eq!(tables[3].rows.len(), 2);

    // The period is a board setting: 14, 30 (default) or 90.
    let mut s = ferris_idea_core::tickets::board::BoardSettings::default();
    assert_eq!(s.lean_days, 30);
    assert!(s.set_lean_days(45).is_err());
    s.set_lean_days(90).unwrap();
    let file = dir.join("ticket-boards.toml");
    let root = dir.join("ws");
    std::fs::create_dir_all(&root).unwrap();
    ferris_idea_core::tickets::board::save_board_settings(&file, &root, &s).unwrap();
    let (back, problem) = ferris_idea_core::tickets::board::load_board_settings(&file, &root);
    assert_eq!((back.lean_days, problem), (90, None));
    let _ = std::fs::remove_dir_all(&dir);
}
