//! SPEC-0352 v7 AK-37 (core part): the roadmap — epic spans from own dates or children with their
//! sources, progress with points, lateness, milestones and unscheduled epics.

use ferris_idea_core::tickets::planning::Day;
use ferris_idea_core::tickets::roadmap::{Source, roadmap};
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, NewItem, State, Store, StoreKind, Ticket,
};

const NOW: u64 = 1_795_000_000;

fn day(s: &str) -> Day {
    Day::parse(s).unwrap()
}

#[test]
fn epics_span_their_children_and_show_progress() {
    let dir = std::env::temp_dir().join(format!("ferris-idea-roadmap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::new(dir.join("store"), StoreKind::Private);
    let ada = Actor::person("ada");
    let make = |kind: Kind, title: &str, f: &dyn Fn(&mut NewItem)| {
        let loaded = store.load();
        let mut new = NewItem::new(kind, title);
        f(&mut new);
        let plan = store.plan_create(&loaded, new, &ada, NOW).unwrap();
        store.apply(&plan, false).unwrap();
        plan.item.id
    };
    let e1 = make(Kind::Epic, "Login", &|n| {
        n.planning.due = Some(day("2026-11-21"))
    });
    let a = make(Kind::Task, "a", &|n| {
        n.parent = Some(e1.clone());
        n.planning.estimate = Some(3);
    });
    make(Kind::Task, "b", &|n| {
        n.parent = Some(e1.clone());
        n.planning.estimate = Some(5);
        n.planning.duration = Some(3);
    });
    make(Kind::Epic, "Search", &|n| {
        n.planning.start = Some(day("2026-11-25"));
        n.planning.due = Some(day("2026-11-30"));
    });
    make(Kind::Epic, "Later", &|_| {});
    make(Kind::Milestone, "Beta", &|n| {
        n.planning.due = Some(day("2026-11-28"))
    });
    for s in [
        State::Ready,
        State::InProgress,
        State::InReview,
        State::Done,
    ] {
        let loaded = store.load();
        let change = ItemChange {
            state: Some(s),
            ..ItemChange::default()
        };
        let p = store
            .plan_update(&loaded, &a, change, &ada, NOW + 3_600)
            .unwrap();
        store.apply(&p, false).unwrap();
    }

    let loaded = store.load();
    let shown: Vec<&Ticket> = loaded.tickets.iter().collect();
    let r = roadmap(&loaded, &shown, day("2026-11-20"), false);
    let titles: Vec<&str> = r
        .epics
        .iter()
        .map(|e| e.ticket.item.title.as_str())
        .collect();
    assert_eq!(titles, ["Login", "Search"]);
    let login = &r.epics[0];
    assert_eq!(
        (login.start_from, login.finish, login.finish_from),
        (
            Some(Source::Children),
            Some(day("2026-11-22")),
            Some(Source::Own)
        )
    );
    assert_eq!(
        (login.children, login.done, login.points),
        (2, 1, Some((3, 8)))
    );
    assert_eq!((login.progress, login.late_by), (0.38, Some(1)));
    let search = &r.epics[1];
    assert_eq!(
        (
            search.start,
            search.finish,
            search.children,
            search.progress,
            search.late_by
        ),
        (
            Some(day("2026-11-25")),
            Some(day("2026-12-01")),
            0,
            0.0,
            None
        )
    );
    let unscheduled: Vec<&str> = r
        .unscheduled
        .iter()
        .map(|t| t.item.title.as_str())
        .collect();
    assert_eq!(unscheduled, ["Later"]);
    assert_eq!(r.milestones.len(), 1);
    assert_eq!(r.milestones[0].day, Some(day("2026-11-28")));

    // The export: epics, the unscheduled ones last, then milestones (behaviour 116).
    let tables = ferris_idea_core::tickets::export::roadmap_tables(&r);
    assert_eq!(tables[0].name, "Epics");
    assert_eq!(tables[0].rows.len(), r.epics.len() + 1);
    assert_eq!(tables[0].rows.last().unwrap()[1], "Later");
    assert_eq!(tables[1].rows[0][2], "2026-11-28");

    // The scale is a board setting, months by default.
    use ferris_idea_core::tickets::board::{BoardSettings, RoadmapScale};
    assert_eq!(BoardSettings::default().roadmap_scale, RoadmapScale::Months);
    assert_eq!(
        RoadmapScale::from_name("quarters"),
        Some(RoadmapScale::Quarters)
    );
    assert_eq!(RoadmapScale::from_name("weeks"), None);
}
