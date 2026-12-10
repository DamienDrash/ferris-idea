//! SPEC-0352 v4 AK-21 to AK-23: the Scrum board, the Gantt schedule and the Eisenhower matrix
//! computed from a store and a given day.

use std::path::PathBuf;

use ferris_idea_core::tickets::plan_boards::{
    self as pb, Quadrant, matrix, move_to_quadrant, schedule, scrum,
};
use ferris_idea_core::tickets::planning::{Day, Iteration, PlanningChange, save_iteration};
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, NewItem, Priority, State, Store, StoreKind, id_from,
};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-plan-boards-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn day(s: &str) -> Day {
    Day::parse(s).unwrap()
}

/// Noon of `s` in seconds.
fn at(s: &str) -> u64 {
    u64::try_from(day(s).0 * 86_400 + 43_200).unwrap()
}

struct Fixture {
    store: Store,
    n: u8,
}

impl Fixture {
    fn new(name: &str) -> Self {
        Fixture {
            store: Store::new(temp(name).join("store"), StoreKind::Private),
            n: 0,
        }
    }

    /// Creates an item on `on` with ids in creation order, so keys sort as created.
    fn item(&mut self, kind: Kind, title: &str, on: &str, f: impl FnOnce(&mut NewItem)) -> String {
        self.n += 1;
        let mut new = NewItem::new(kind, title);
        f(&mut new);
        let loaded = self.store.load();
        let id = id_from(1_795_000_000_000 + u64::from(self.n), [self.n; 10]);
        let plan = self
            .store
            .plan_create_with_id(&loaded, new, &Actor::person("ada"), at(on), id)
            .unwrap();
        self.store.apply(&plan, false).unwrap();
        plan.item.id
    }

    fn change(&self, id: &str, c: ItemChange, on: &str) {
        let loaded = self.store.load();
        let plan = self
            .store
            .plan_update(&loaded, id, c, &Actor::person("ada"), at(on))
            .unwrap();
        self.store.apply(&plan, false).unwrap();
    }

    fn walk(&self, id: &str, states: &[State], on: &str) {
        for s in states {
            self.change(
                id,
                ItemChange {
                    state: Some(*s),
                    ..Default::default()
                },
                on,
            );
        }
    }

    fn key(&self, id: &str) -> String {
        self.store.load().resolve(id).unwrap().key.clone()
    }
}

fn planned(estimate: Option<u32>, iteration: &str) -> impl FnOnce(&mut NewItem) {
    let iteration = iteration.to_owned();
    move |n: &mut NewItem| {
        n.planning.estimate = estimate;
        n.planning.iteration = (!iteration.is_empty()).then_some(iteration);
    }
}

const DONE: [State; 4] = [
    State::Ready,
    State::InProgress,
    State::InReview,
    State::Done,
];

/// AK-21: backlog, groups, burndown and burnup from the event log, velocity, unestimated and
/// unverified items.
#[test]
fn the_scrum_board_follows_the_event_log() {
    let mut f = Fixture::new("scrum");
    for (name, start, end) in [
        ("S1", "2026-11-02", "2026-11-08"),
        ("S2", "2026-11-09", "2026-11-15"),
        ("S3", "2026-11-16", "2026-11-29"),
    ] {
        let it = Iteration {
            name: name.into(),
            start: day(start),
            end: day(end),
            goal: String::new(),
        };
        save_iteration(f.store.root(), &it).unwrap();
    }
    let a = f.item(Kind::Task, "A", "2026-11-02", planned(Some(3), "S1"));
    f.walk(&a, &DONE, "2026-11-05");
    let b = f.item(Kind::Task, "B", "2026-11-02", planned(Some(5), "S1"));
    let c = f.item(Kind::Task, "C", "2026-11-09", planned(Some(2), "S2"));
    f.walk(&c, &DONE, "2026-11-10");
    let d = f.item(Kind::Bug, "D", "2026-11-16", planned(Some(8), "S3"));
    f.walk(&d, &DONE, "2026-11-18");
    let e = f.item(Kind::Task, "E", "2026-11-16", planned(Some(5), "S3"));
    f.walk(&e, &[State::Ready, State::InProgress], "2026-11-17");
    let unest = f.item(Kind::Task, "F", "2026-11-16", planned(None, "S3"));
    let g = f.item(Kind::Task, "G", "2026-11-20", planned(Some(1), "S3"));
    let h = f.item(Kind::Task, "H", "2026-11-21", |n| {
        n.priority = Priority::High
    });
    let _epic = f.item(Kind::Epic, "Epic", "2026-11-21", |_| {});

    let loaded = f.store.load();
    let shown: Vec<_> = loaded.tickets.iter().collect();
    let today = day("2026-11-25");
    let s = scrum(&loaded, &shown, None, today, false).unwrap();
    // Backlog: H (high) before B (carried over from S1); the epic is left out.
    let backlog: Vec<(&str, Option<&str>)> = s
        .backlog
        .iter()
        .map(|r| (r.ticket.item.title.as_str(), r.carried_from.as_deref()))
        .collect();
    assert_eq!(backlog, [("H", None), ("B", Some("S1"))]);
    assert_eq!((s.backlog_points, s.backlog_unestimated), (5, 1));
    // The current iteration and its groups.
    assert_eq!(s.iteration.unwrap().name, "S3");
    assert_eq!(s.days_left, Some(5));
    let groups: Vec<(&str, Vec<&str>, u32)> = s
        .groups
        .iter()
        .map(|g| {
            (
                g.name,
                g.tickets.iter().map(|t| t.item.title.as_str()).collect(),
                g.points,
            )
        })
        .collect();
    assert_eq!(
        groups,
        [
            ("to do", vec!["F", "G"], 1),
            ("in progress", vec!["E"], 5),
            ("done", vec!["D"], 8),
        ]
    );
    // Burndown and burnup per day; G counts from the day it was created.
    let days: Vec<(String, u32, u32, u32)> = s
        .days
        .iter()
        .map(|p| (p.day.to_string(), p.remaining, p.done, p.scope))
        .collect();
    assert_eq!(days.len(), 10);
    assert_eq!(days[0], ("2026-11-16".into(), 13, 0, 13));
    assert_eq!(days[2], ("2026-11-18".into(), 5, 8, 13));
    assert_eq!(days[4], ("2026-11-20".into(), 6, 8, 14));
    assert_eq!(days[9], ("2026-11-25".into(), 6, 8, 14));
    assert_eq!(s.days[0].ideal, 13.0);
    assert_eq!(s.days[7].ideal, 6.0);
    // Velocity of the ended iterations and its mean.
    let v: Vec<(&str, u32)> = s
        .velocity
        .iter()
        .map(|v| (v.iteration.as_str(), v.done))
        .collect();
    assert_eq!(v, [("S1", 3), ("S2", 2)]);
    assert_eq!(s.velocity_mean, Some(2.5));
    assert_eq!(s.unestimated, [f.key(&unest)]);
    assert_eq!(s.unverified, 0);
    // A chosen iteration, an unknown one, and none before the first.
    let s1 = scrum(&loaded, &shown, Some("S1"), today, false).unwrap();
    assert_eq!(s1.days_left, None);
    assert_eq!(s1.groups[2].points, 3);
    assert!(scrum(&loaded, &shown, Some("S9"), today, false).is_err());
    assert_eq!(
        pb::chosen_iteration(&loaded.iterations, day("2026-10-01"))
            .unwrap()
            .name,
        "S1"
    );
    // An item made unverified by a hand edit is left out and counted.
    let mut edited = loaded.clone();
    edited
        .tickets
        .iter_mut()
        .find(|t| t.item.id == g)
        .unwrap()
        .state_verified = false;
    let shown: Vec<_> = edited.tickets.iter().collect();
    let s = scrum(&edited, &shown, None, today, false).unwrap();
    assert_eq!(s.unverified, 1);
    assert_eq!(s.days[9].scope, 13);
    let _ = (b, h);
}

/// AK-22: earliest and latest dates, slack, the critical path, a late milestone, a done item
/// and a cycle left out.
#[test]
fn the_schedule_follows_the_critical_path_method() {
    let mut f = Fixture::new("gantt");
    let dur = |n: u32| move |x: &mut NewItem| x.planning.duration = Some(n);
    let a = f.item(Kind::Task, "A", "2026-11-20", dur(2));
    let b = f.item(Kind::Task, "B", "2026-11-20", |x| {
        x.planning.duration = Some(3);
    });
    let c = f.item(Kind::Task, "C", "2026-11-20", |_| {});
    let m = f.item(Kind::Milestone, "M", "2026-11-20", |x| {
        x.planning.due = Some(day("2026-11-29"));
    });
    let e = f.item(Kind::Task, "E", "2026-11-19", |x| {
        x.planning.start = Some(day("2026-12-01"));
        x.planning.due = Some(day("2026-12-03"));
    });
    let done = f.item(Kind::Task, "Done", "2026-11-18", |_| {});
    f.walk(&done, &[State::Ready, State::InProgress], "2026-11-20");
    f.walk(&done, &[State::InReview, State::Done], "2026-11-22");
    let x = f.item(Kind::Task, "X", "2026-11-20", |_| {});
    let y = f.item(Kind::Task, "Y", "2026-11-20", |_| {});
    let dep = |on: &String| ItemChange {
        add_depends_on: vec![on.clone()],
        ..Default::default()
    };
    f.change(&b, dep(&a), "2026-11-21");
    f.change(&c, dep(&a), "2026-11-21");
    f.change(&m, dep(&b), "2026-11-21");
    f.change(&x, dep(&y), "2026-11-21");
    let mut loaded = f.store.load();
    // A cycle only a hand edit can make.
    loaded
        .tickets
        .iter_mut()
        .find(|t| t.item.id == y)
        .unwrap()
        .item
        .depends_on
        .insert(x.clone());
    let s = schedule(&loaded, day("2026-11-25"));
    let row = |id: &str| {
        let b = s.bars.iter().find(|b| b.ticket.item.id == id).unwrap();
        (
            b.start.to_string(),
            b.finish.to_string(),
            b.latest_start.to_string(),
            b.slack,
            b.critical,
        )
    };
    let r = |a: &str, b: &str, c: &str, slack: i64, crit: bool| {
        (a.to_owned(), b.to_owned(), c.to_owned(), slack, crit)
    };
    assert_eq!(
        row(&a),
        r("2026-11-25", "2026-11-27", "2026-11-29", 4, false)
    );
    // E fixes the project's finish on 2026-12-04, so the chain A–B–M has slack.
    assert_eq!(
        row(&e),
        r("2026-12-01", "2026-12-04", "2026-12-01", 0, true)
    );
    assert_eq!(
        row(&b),
        r("2026-11-27", "2026-11-30", "2026-12-01", 4, false)
    );
    assert_eq!(
        row(&c),
        r("2026-11-27", "2026-11-28", "2026-12-03", 6, false)
    );
    assert_eq!(
        row(&m),
        r("2026-11-30", "2026-11-30", "2026-12-04", 4, false)
    );
    let mb = s.bars.iter().find(|b| b.ticket.item.id == m).unwrap();
    assert!(mb.milestone() && mb.duration == 0);
    assert_eq!(mb.late_by, Some(1));
    assert_eq!(s.finish, Some(day("2026-12-04")));
    assert_eq!(s.critical_path.len(), 1);
    let db = s.bars.iter().find(|b| b.ticket.item.id == done).unwrap();
    assert!(db.done && !db.critical);
    assert_eq!(
        (db.start.to_string(), db.finish.to_string()),
        ("2026-11-20".into(), "2026-11-23".into())
    );
    assert_eq!(s.cycles.len(), 1);
    assert!(
        s.bars
            .iter()
            .all(|b| b.ticket.item.id != x && b.ticket.item.id != y)
    );
    // Bars by earliest start, then key.
    let starts: Vec<Day> = s.bars.iter().map(|b| b.start).collect();
    assert!(starts.windows(2).all(|w| w[0] <= w[1]));

    // Without E, the chain A–B–M is the critical path, from the item to do first.
    loaded.tickets.retain(|t| t.item.id != e);
    let s = schedule(&loaded, day("2026-11-25"));
    let path: Vec<&str> = s
        .critical_path
        .iter()
        .map(|&i| s.bars[i].ticket.item.title.as_str())
        .collect();
    assert_eq!(path, ["A", "B", "M"]);
    let cb = s.bars.iter().find(|b| b.ticket.item.id == c).unwrap();
    assert_eq!((cb.slack, cb.critical), (2, false));
}

/// AK-23: quadrants from priority and urgency, and moves between them.
#[test]
fn the_matrix_sorts_by_importance_and_urgency() {
    let mut f = Fixture::new("eisenhower");
    let today = day("2026-11-25");
    let p1 = f.item(Kind::Bug, "P1", "2026-11-20", |n| {
        n.priority = Priority::Critical;
        n.planning.urgent = true;
    });
    let p2 = f.item(Kind::Task, "P2", "2026-11-20", |n| {
        n.priority = Priority::High;
        n.planning.due = Some(day("2026-11-30"));
    });
    let p3 = f.item(Kind::Task, "P3", "2026-11-20", |n| {
        n.planning.due = Some(day("2026-11-26"));
    });
    let p4 = f.item(Kind::Task, "P4", "2026-11-20", |n| {
        n.priority = Priority::Low
    });
    let _epic = f.item(Kind::Epic, "Epic", "2026-11-20", |n| {
        n.priority = Priority::High;
    });
    let closed = f.item(Kind::Task, "Closed", "2026-11-20", |n| {
        n.priority = Priority::High;
    });
    f.walk(&closed, &DONE, "2026-11-21");
    let loaded = f.store.load();
    let shown: Vec<_> = loaded.tickets.iter().collect();
    let names = |days: u32| -> Vec<(Quadrant, Vec<String>)> {
        matrix(&shown, today, days)
            .into_iter()
            .map(|(q, v)| (q, v.iter().map(|t| t.item.title.clone()).collect()))
            .collect()
    };
    let s = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        names(3),
        [
            (Quadrant::DoNow, s(&["P1"])),
            (Quadrant::Plan, s(&["P2"])),
            (Quadrant::HandOff, s(&["P3"])),
            (Quadrant::Later, s(&["P4"])),
        ]
    );
    assert_eq!(names(7)[0], (Quadrant::DoNow, s(&["P1", "P2"])));
    let t = |id: &str| loaded.resolve(id).unwrap();
    let c = move_to_quadrant(t(&p4), Quadrant::DoNow, today, 3).unwrap();
    assert_eq!(c.priority, Some(Priority::High));
    assert_eq!(c.planning.urgent, Some(true));
    let c = move_to_quadrant(t(&p1), Quadrant::Later, today, 3).unwrap();
    assert_eq!(c.priority, Some(Priority::Normal));
    assert_eq!(c.planning.urgent, Some(false));
    let refused = move_to_quadrant(t(&p3), Quadrant::Later, today, 3).unwrap_err();
    assert!(
        refused.contains("urgent by its due date 2026-11-26"),
        "{refused}"
    );
    let c = move_to_quadrant(t(&p3), Quadrant::DoNow, today, 3).unwrap();
    assert_eq!(c.priority, Some(Priority::High));
    assert_eq!(c.planning, PlanningChange::default());
    assert_eq!(
        move_to_quadrant(t(&p2), Quadrant::Plan, today, 3).unwrap(),
        ItemChange::default()
    );
    f.change(
        &p4,
        move_to_quadrant(t(&p4), Quadrant::DoNow, today, 3).unwrap(),
        "2026-11-25",
    );
    let loaded = f.store.load();
    assert_eq!(
        pb::quadrant(loaded.resolve(&p4).unwrap(), today, 3),
        Quadrant::DoNow
    );
}

/// SPEC-0352 v6 AK-27: the cumulative flow diagram counts each day's states by the event log, an
/// item from its creation on, an unverified item apart and closed states only with Show Closed.
#[test]
fn the_cumulative_flow_diagram_counts_states_per_day() {
    use ferris_idea_core::tickets::cfd::{cfd, states};
    let mut f = Fixture::new("cfd");
    let a = f.item(Kind::Task, "A", "2026-11-01", |_| {});
    f.walk(&a, &[State::Ready, State::InProgress], "2026-11-20");
    f.walk(&a, &[State::InReview, State::Done], "2026-11-22");
    let b = f.item(Kind::Task, "B", "2026-11-01", |_| {});
    f.walk(&b, &[State::Ready], "2026-11-19");
    let late = f.item(Kind::Bug, "Late", "2026-11-23", |_| {});
    let gone = f.item(Kind::Task, "Gone", "2026-11-01", |_| {});
    f.walk(&gone, &[State::Cancelled], "2026-11-21");
    let odd = f.item(Kind::Task, "Odd", "2026-11-01", |_| {});

    let mut loaded = f.store.load();
    loaded
        .tickets
        .iter_mut()
        .find(|t| t.item.id == odd)
        .unwrap()
        .state_verified = false;
    let shown: Vec<_> = loaded.tickets.iter().collect();
    let today = day("2026-11-25");
    let c = cfd(&shown, today, 14, false);
    assert_eq!(c.states, states(false));
    assert!(!c.states.contains(&State::Cancelled));
    assert_eq!(c.days.len(), 14);
    assert_eq!(c.days[0].day, day("2026-11-12"));
    assert_eq!(c.days[13].day, today);
    assert_eq!(c.unverified, 1);
    let col = |s: State| c.states.iter().position(|x| *x == s).unwrap();
    let on = |d: &str, s: State| {
        let i = (day(d).0 - day("2026-11-12").0) as usize;
        c.days[i].counts[col(s)]
    };
    // 12 Nov: A, B and Gone proposed (Gone counts only with Show Closed after its cancel).
    assert_eq!(on("2026-11-12", State::Proposed), 3);
    assert_eq!(on("2026-11-19", State::Proposed), 2);
    assert_eq!(on("2026-11-19", State::Ready), 1);
    assert_eq!(on("2026-11-20", State::InProgress), 1);
    assert_eq!(on("2026-11-21", State::Proposed), 0);
    assert_eq!(on("2026-11-22", State::Done), 1);
    assert_eq!(on("2026-11-22", State::InProgress), 0);
    // Late counts from its creation on.
    assert_eq!(on("2026-11-22", State::Proposed), 0);
    assert_eq!(on("2026-11-23", State::Proposed), 1);
    assert_eq!(c.done_in_period, 1);
    let last: Vec<_> = c.last().into_iter().filter(|(_, n)| *n > 0).collect();
    assert_eq!(
        last,
        vec![(State::Proposed, 1), (State::Ready, 1), (State::Done, 1)]
    );
    let closed = cfd(&shown, today, 14, true);
    let i = closed
        .states
        .iter()
        .position(|x| *x == State::Cancelled)
        .unwrap();
    assert_eq!(closed.days[9].counts[i], 1);
    assert_eq!(closed.days[8].counts[i], 0);
    // A period that starts before every item counts nothing on its first days.
    let long = cfd(&shown, today, 90, false);
    assert_eq!(long.days.len(), 90);
    assert!(long.days[0].counts.iter().all(|n| *n == 0));
    let _ = late;
}

/// SPEC-0352 v6 behaviour 85: 2,000 items over 90 days in well under the budget. Named
/// `…within_budget…` so nextest runs it alone (.config/nextest.toml) and the gate leaves it out.
#[test]
fn the_cumulative_flow_diagram_of_many_items_is_within_budget() {
    use ferris_idea_core::tickets::cfd::cfd;
    let mut f = Fixture::new("cfd-many");
    let one = f.item(Kind::Task, "One", "2026-10-01", |_| {});
    f.walk(&one, &DONE, "2026-11-01");
    let loaded = f.store.load();
    let shown: Vec<_> = std::iter::repeat_n(&loaded.tickets[0], 2_000).collect();
    let t = std::time::Instant::now();
    let c = cfd(&shown, day("2026-11-25"), 90, false);
    // The reference machine's budget is 100 ms; a loaded test machine gets ten times that.
    assert!(t.elapsed().as_millis() < 1_000, "{:?}", t.elapsed());
    assert_eq!(c.done_in_period, 2_000);
}
