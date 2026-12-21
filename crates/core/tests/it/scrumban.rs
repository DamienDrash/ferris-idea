//! SPEC-0352 v7 AK-34: the Scrumban board — Kanban over one iteration with a backlog column of the
//! open items outside it, pulling a backlog card into the iteration, and the planning trigger.

use ferris_idea_core::tickets::board::{BoardSettings, View, boards_file, load_board_settings};
use ferris_idea_core::tickets::export::scrumban_tables;
use ferris_idea_core::tickets::planning::{Day, Iteration, save_iteration};
use ferris_idea_core::tickets::scrumban::{pull, scrumban, to_backlog};
use ferris_idea_core::tickets::stages::Stage;
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, NewItem, Priority, State, Store, StoreKind,
};

const NOW: u64 = 1_795_000_000;

fn day(s: &str) -> Day {
    Day::parse(s).unwrap()
}

#[test]
fn scrumban_pulls_from_the_backlog_and_says_when_to_plan() {
    let dir = std::env::temp_dir().join(format!("ferris-idea-scrumban-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::new(dir.join("store"), StoreKind::Private);
    for (name, start, end) in [
        ("S1", "2026-12-01", "2026-12-14"),
        ("S2", "2026-12-15", "2026-12-28"),
    ] {
        let it = Iteration {
            name: name.into(),
            start: day(start),
            end: day(end),
            goal: String::new(),
        };
        save_iteration(store.root(), &it).unwrap();
    }
    let ada = Actor::person("ada");
    let new = |kind: Kind, title: &str, iteration: Option<&str>, priority: Priority| {
        let loaded = store.load();
        let mut n = NewItem::new(kind, title);
        n.planning.iteration = iteration.map(str::to_owned);
        n.priority = priority;
        let plan = store.plan_create(&loaded, n, &ada, NOW).unwrap();
        store.apply(&plan, false).unwrap();
        plan.item.id
    };
    let a = new(Kind::Task, "in S1", Some("S1"), Priority::Normal);
    let low = new(Kind::Task, "low", None, Priority::Low);
    let high = new(Kind::Bug, "high", Some("S2"), Priority::High);
    new(Kind::Epic, "epic", None, Priority::Normal);
    let loaded = store.load();
    let shown: Vec<_> = loaded.tickets.iter().collect();
    let today = day("2026-12-10");
    let mut settings = BoardSettings {
        view: View::Scrumban,
        ..BoardSettings::default()
    };

    // The current iteration; the backlog holds the open items outside it, no epic, by priority.
    let s = scrumban(&loaded, &shown, None, false, false, &settings, today).unwrap();
    assert_eq!(s.iteration.unwrap().name, "S1");
    let backlog: Vec<&str> = s.backlog.iter().map(|t| t.item.title.as_str()).collect();
    assert_eq!(backlog, ["high", "low"]);
    let cards: usize = s.board.columns.iter().map(|c| c.cards.len()).sum();
    assert_eq!(cards, 1);
    assert_eq!(s.days_left, Some(5));
    assert_eq!(s.planning_due, None, "the trigger is off by default");

    // "All items": every item on the board, no backlog, no trigger.
    let all = scrumban(&loaded, &shown, None, true, false, &settings, today).unwrap();
    assert!(all.backlog.is_empty() && all.iteration.is_none());
    assert_eq!(
        all.board
            .columns
            .iter()
            .map(|c| c.cards.len())
            .sum::<usize>(),
        4
    );
    assert!(scrumban(&loaded, &shown, Some("S9"), false, false, &settings, today).is_err());

    // The planning trigger counts the iteration's items in `ready`, or in the stage holding it.
    assert!(settings.set_ready_trigger(100).is_err());
    settings.set_ready_trigger(2).unwrap();
    let s = scrumban(&loaded, &shown, None, false, false, &settings, today).unwrap();
    let due = s.planning_due.unwrap();
    assert_eq!((due.ready, due.trigger), (0, 2));
    assert_eq!(due.line(), "below the planning trigger: 0 of 2");
    settings
        .set_stages(vec![Stage {
            name: "Next".into(),
            states: vec![State::Proposed, State::Ready],
            wip: None,
        }])
        .unwrap();
    let s = scrumban(&loaded, &shown, None, false, false, &settings, today).unwrap();
    assert_eq!(
        s.planning_due.unwrap().ready,
        1,
        "`a` is proposed, in the stage"
    );

    // Pulling: the iteration and the state as one change; a refused state keeps the iteration.
    let t = loaded.resolve(&low).unwrap();
    let (change, refused) = pull(t, "S1", State::Ready, &BoardSettings::default());
    assert_eq!(refused, None);
    assert_eq!(change.state, Some(State::Ready));
    assert_eq!(change.planning.iteration, Some(Some("S1".to_owned())));
    let (change, refused) = pull(t, "S1", State::Done, &BoardSettings::default());
    assert!(refused.unwrap().contains("cannot go to"));
    assert_eq!(change.state, None);
    assert_eq!(change.planning.iteration, Some(Some("S1".to_owned())));
    let plan = store
        .plan_update(&loaded, &low, change, &ada, NOW + 1)
        .unwrap();
    store.apply(&plan, false).unwrap();
    let loaded = store.load();
    assert_eq!(
        loaded
            .resolve(&low)
            .unwrap()
            .item
            .planning
            .iteration
            .as_deref(),
        Some("S1")
    );
    // Back to the backlog: the iteration cleared, the state kept.
    let back: ItemChange = to_backlog();
    assert_eq!(back.planning.iteration, Some(None));
    assert_eq!(back.state, None);

    // The export: the backlog, then the iteration's columns.
    let shown: Vec<_> = loaded.tickets.iter().collect();
    let s = scrumban(&loaded, &shown, None, false, false, &settings, today).unwrap();
    let tables = scrumban_tables(&s);
    assert_eq!(tables[0].name, "Backlog");
    assert_eq!(tables[0].rows.len(), 1, "only `high` stays in the backlog");
    assert_eq!(tables[1].name, "Iteration S1");
    assert_eq!(tables[1].rows.len(), 2);
    let _ = (a, high);

    // The trigger is kept in the settings file; 0 is not written.
    let file = boards_file(&dir.join("agent-permissions.toml"));
    let root = dir.join("ws");
    std::fs::create_dir_all(&root).unwrap();
    ferris_idea_core::tickets::board::save_board_settings(&file, &root, &settings).unwrap();
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("ready_trigger = 2")
    );
    let (back, problem) = load_board_settings(&file, &root);
    assert_eq!(problem, None);
    assert_eq!((back.view, back.ready_trigger), (View::Scrumban, 2));
    let _ = std::fs::remove_dir_all(&dir);
}
