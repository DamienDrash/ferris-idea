//! SPEC-0352 v4 AK-19 and AK-20: the planning fields of a work item, iterations as files of the
//! store, and the board choice with its settings.

use std::path::PathBuf;

use ferris_idea_core::tickets::board::{self, BoardSettings, EstimateUnit, View};
use ferris_idea_core::tickets::planning::{
    Day, Iteration, PlanningChange, iteration_file, load_iterations, save_iteration,
};
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, NewItem, Store, StoreKind, item_toml, parse_item,
};

const NOW: u64 = 1_795_000_000;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-planning-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn day(s: &str) -> Day {
    Day::parse(s).unwrap()
}

fn sprint(name: &str, start: &str, end: &str) -> Iteration {
    Iteration {
        name: name.into(),
        start: day(start),
        end: day(end),
        goal: String::new(),
    }
}

fn plan(change: PlanningChange) -> ItemChange {
    ItemChange {
        planning: change,
        ..ItemChange::default()
    }
}

#[test]
fn days_are_calendar_dates() {
    assert_eq!(day("1970-01-01"), Day(0));
    assert_eq!(day("2026-11-25").to_string(), "2026-11-25");
    assert_eq!(day("2028-02-29").plus(1).to_string(), "2028-03-01");
    assert_eq!(Day::of_secs(NOW).to_string(), "2026-11-18");
    for bad in [
        "2026-02-29",
        "2026-13-01",
        "2026-11-31",
        "26-11-01",
        "2026-1-01",
        "2026-11-+1",
    ] {
        assert_eq!(Day::parse(bad), None, "{bad}");
    }
}

/// AK-19: the fields are written in their order with format 2 only while one is set, each
/// change is one event, bounds and references are refused naming the field, and an agent needs a
/// person's confirmation.
#[test]
fn planning_fields_are_written_checked_and_logged() {
    let dir = temp("fields");
    let store = Store::new(dir.join("store"), StoreKind::Private);
    let person = Actor::person("ada");
    let loaded = store.load();
    let p = store
        .plan_create(
            &loaded,
            NewItem::new(Kind::Task, "Plan login"),
            &person,
            NOW,
        )
        .unwrap();
    store.apply(&p, false).unwrap();
    let id = p.item.id.clone();
    let text = item_toml(&store.load().tickets[0].item);
    assert!(text.contains("format = 1\n"), "{text}");
    save_iteration(store.root(), &sprint("S1", "2026-11-16", "2026-11-29")).unwrap();

    let set = PlanningChange {
        estimate: Some(Some(5)),
        iteration: Some(Some("S1".into())),
        start: Some(Some(day("2026-11-18"))),
        due: Some(Some(day("2026-11-20"))),
        duration: Some(Some(3)),
        urgent: Some(true),
        rank: None,
    };
    let loaded = store.load();
    let p = store
        .plan_update(&loaded, &id, plan(set), &person, NOW + 10)
        .unwrap();
    assert_eq!(
        p.changed(),
        [
            "estimate",
            "iteration",
            "start",
            "due",
            "duration",
            "urgent"
        ]
    );
    assert!(p.approval_needed.is_empty());
    store.apply(&p, false).unwrap();
    let t = &store.load().tickets[0];
    let text = item_toml(&t.item);
    assert!(text.contains("format = 2\n"), "{text}");
    let order: Vec<usize> = [
        "created_by =",
        "estimate = 5",
        "iteration = \"S1\"",
        "start = \"2026-11-18\"",
        "due = \"2026-11-20\"",
        "duration = 3",
        "urgent = true",
    ]
    .iter()
    .map(|k| text.find(k).unwrap_or_else(|| panic!("{k} in {text}")))
    .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{text}");
    assert_eq!(parse_item(&text).unwrap(), t.item);
    assert!(t.state_verified);

    // Refusals name the field; nothing is written.
    let loaded = store.load();
    let refuse = |c: PlanningChange| {
        store
            .plan_update(&loaded, &id, plan(c), &person, NOW + 20)
            .unwrap_err()
    };
    assert!(
        refuse(PlanningChange {
            estimate: Some(Some(1000)),
            ..Default::default()
        })
        .contains("`estimate`")
    );
    assert!(
        refuse(PlanningChange {
            duration: Some(Some(0)),
            ..Default::default()
        })
        .contains("`duration`")
    );
    assert!(
        refuse(PlanningChange {
            due: Some(Some(day("2026-11-17"))),
            ..Default::default()
        })
        .contains("`due`")
    );
    assert!(
        refuse(PlanningChange {
            iteration: Some(Some("S9".into())),
            ..Default::default()
        })
        .contains("`iteration` names no iteration")
    );

    // An agent's change of a planning field needs a person's confirmation.
    let agent = Actor::agent("claude-code 2.1");
    let p = store
        .plan_update(
            &loaded,
            &id,
            plan(PlanningChange {
                estimate: Some(Some(8)),
                ..Default::default()
            }),
            &agent,
            NOW + 30,
        )
        .unwrap();
    assert_eq!(p.approval_needed, ["changing estimate"]);
    assert!(store.apply(&p, false).is_err());
    store.apply(&p, true).unwrap();
    let t = &store.load().tickets[0];
    assert_eq!(t.item.planning.estimate, Some(8));
    let last = t.events.last().unwrap();
    assert_eq!(last.field, "estimate");
    assert_eq!(last.approved_by.as_deref(), Some("person:window"));

    // Clearing every field goes back to format 1; an iteration removed by hand does not block
    // other changes.
    std::fs::remove_file(iteration_file(store.root(), "S1")).unwrap();
    let clear = PlanningChange {
        estimate: Some(None),
        start: Some(None),
        due: Some(None),
        duration: Some(None),
        urgent: Some(false),
        ..Default::default()
    };
    let loaded = store.load();
    let p = store
        .plan_update(&loaded, &id, plan(clear), &person, NOW + 40)
        .unwrap();
    store.apply(&p, false).unwrap();
    let loaded = store.load();
    let p = store
        .plan_update(
            &loaded,
            &id,
            plan(PlanningChange {
                iteration: Some(None),
                ..Default::default()
            }),
            &person,
            NOW + 50,
        )
        .unwrap();
    store.apply(&p, false).unwrap();
    let text = item_toml(&store.load().tickets[0].item);
    assert!(
        text.contains("format = 1\n") && !text.contains("urgent"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-20: iteration files with the envelope and their bounds; the board choice, unit and urgent
/// days per workspace.
#[test]
fn iterations_and_board_choice_are_kept() {
    let dir = temp("iterations");
    let root = dir.join("store");
    let mut s2 = sprint("S2", "2026-11-30", "2026-12-13");
    s2.goal = "Login works".into();
    save_iteration(&root, &s2).unwrap();
    save_iteration(&root, &sprint("S1", "2026-11-16", "2026-11-29")).unwrap();
    let text = std::fs::read_to_string(iteration_file(&root, "S2")).unwrap();
    assert!(text.starts_with("[ferris-idea]\nkind = \"work-iteration\"\nformat = 1\n"));
    let (its, problems) = load_iterations(&root);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(
        its.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
        ["S1", "S2"]
    );
    assert_eq!(its[1], s2);
    assert!(its[0].contains(day("2026-11-29")) && !its[0].contains(day("2026-11-30")));
    assert!(
        save_iteration(&root, &sprint("Bad", "2026-11-30", "2026-11-29"))
            .unwrap_err()
            .contains("`end`")
    );
    assert!(
        save_iteration(&root, &sprint("Long", "2026-01-01", "2026-06-01"))
            .unwrap_err()
            .contains("at most 92 days")
    );
    assert!(save_iteration(&root, &sprint("two words", "2026-01-01", "2026-01-02")).is_err());
    std::fs::write(iteration_file(&root, "S3"), s2.toml()).unwrap();
    let (its, problems) = load_iterations(&root);
    assert_eq!(its.len(), 2);
    assert!(problems[0].contains("not its file's name"), "{problems:?}");

    let file = board::boards_file(&dir.join("agent-permissions.toml"));
    let ws = dir.join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let mut s = BoardSettings {
        view: View::Gantt,
        estimate_unit: EstimateUnit::Hours,
        ..BoardSettings::default()
    };
    assert_eq!(s.urgent_days, 3);
    assert!(s.set_urgent_days(91).is_err());
    s.set_urgent_days(7).unwrap();
    board::save_board_settings(&file, &ws, &s).unwrap();
    let (back, problem) = board::load_board_settings(&file, &ws);
    assert_eq!(problem, None);
    assert_eq!(back, s);
    assert_eq!(View::from_name("eisenhower"), Some(View::Eisenhower));
    assert_eq!(View::Board.label(), "Kanban");
    // A default stays out of the file.
    board::save_board_settings(&file, &ws, &BoardSettings::default()).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        !text.contains("urgent_days") && !text.contains("estimate_unit"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
