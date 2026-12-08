//! SPEC-0352 v7 AK-32 (core part): stages over adjacent Kanban columns — the checks, one column
//! per stage with its count and limit, the states' own limits removed, the settings file, and a
//! drop that takes the first state the table allows.

use ferris_idea_core::tickets::board::{self, BoardSettings};
use ferris_idea_core::tickets::stages::{self, Stage};
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, NewItem, State, Store, StoreKind, Ticket,
};

const NOW: u64 = 1_795_000_000;

fn stage(name: &str, states: &[State], wip: Option<u32>) -> Stage {
    Stage {
        name: name.into(),
        states: states.to_vec(),
        wip,
    }
}

#[test]
fn stages_are_checked_and_shown_as_one_column() {
    use State::*;
    for (bad, why) in [
        (vec![stage("Doing", &[Ready, InProgress], None)], "adjacent"),
        (
            vec![stage("Doing", &[InReview, Done], None)],
            "only proposed to blocked",
        ),
        (
            vec![stage("a", &[Ready], None), stage("a", &[Assigned], None)],
            "twice",
        ),
        (
            vec![
                stage("a", &[Ready], None),
                stage("b", &[Ready, Assigned], None),
            ],
            "another stage",
        ),
        (vec![stage("has space", &[Ready], None)], "stage 1"),
        (vec![stage("a", &[], None)], "no state"),
        (vec![stage("a", &[Ready], Some(100))], "WIP limit"),
    ] {
        let err = stages::check(&bad).unwrap_err();
        assert!(err.contains(why), "{err} should name {why}");
    }

    let dir = std::env::temp_dir().join(format!("ferris-idea-stages-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::new(dir.join("store"), StoreKind::Private);
    let ada = Actor::person("ada");
    let mut ids = Vec::new();
    for (title, to) in [
        ("a", vec![]),
        ("b", vec![Ready, InProgress]),
        ("c", vec![Ready]),
    ] {
        let loaded = store.load();
        let plan = store
            .plan_create(&loaded, NewItem::new(Kind::Task, title), &ada, NOW)
            .unwrap();
        store.apply(&plan, false).unwrap();
        for s in to {
            let loaded = store.load();
            let change = ItemChange {
                state: Some(s),
                ..ItemChange::default()
            };
            let p = store
                .plan_update(&loaded, &plan.item.id, change, &ada, NOW + 1)
                .unwrap();
            store.apply(&p, false).unwrap();
        }
        ids.push(plan.item.id);
    }

    let mut settings = BoardSettings::default();
    settings.set_wip(InProgress, 3).unwrap();
    settings
        .set_stages(vec![stage(
            "Doing",
            &[Assigned, InProgress, InReview],
            Some(1),
        )])
        .unwrap();
    assert!(
        settings.wip.is_empty(),
        "the states' own limits are removed"
    );
    assert!(settings.set_wip(InReview, 2).unwrap_err().contains("Doing"));

    // The settings file keeps the stages.
    let grant = dir.join("settings").join("agent-permissions.toml");
    std::fs::create_dir_all(grant.parent().unwrap()).unwrap();
    let file = board::boards_file(&grant);
    let root = dir.join("ws");
    std::fs::create_dir_all(&root).unwrap();
    board::save_board_settings(&file, &root, &settings).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("[[workspace.stage]]"), "{text}");
    let (back, problem) = board::load_board_settings(&file, &root);
    assert_eq!((back.stages, problem), (settings.stages.clone(), None));

    let loaded = store.load();
    let shown: Vec<&Ticket> = loaded.tickets.iter().collect();
    let b = board::board(&loaded.tickets, &shown, false, &settings);
    let heads: Vec<String> = b
        .columns
        .iter()
        .map(|c| c.stage.clone().unwrap_or_else(|| c.state.to_string()))
        .collect();
    assert_eq!(
        heads,
        [
            "proposed",
            "ready",
            "Doing",
            "blocked",
            "done",
            "failed",
            "cancelled"
        ]
    );
    let doing = &b.columns[2];
    assert_eq!(
        (doing.total, doing.wip, doing.over_limit()),
        (1, Some(1), None)
    );
    assert_eq!(
        stages::states_line(&doing.states),
        "assigned · in progress · in review"
    );

    // A drop on the stage: `ready` without an assignee skips `assigned` for `in_progress`;
    // `proposed` can go to none of them; its own stage only reorders.
    let by = |title: &str| {
        loaded
            .tickets
            .iter()
            .find(|t| t.item.title == title)
            .unwrap()
    };
    assert_eq!(stages::target(by("c"), &doing.states), Ok(InProgress));
    let err = stages::target(by("a"), &doing.states).unwrap_err();
    assert!(
        err.contains("it can go to: ready, blocked, cancelled"),
        "{err}"
    );
    assert_eq!(stages::target(by("b"), &doing.states), Err(String::new()));
}
