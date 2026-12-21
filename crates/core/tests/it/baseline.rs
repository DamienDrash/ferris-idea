//! SPEC-0352 v7 AK-38 (core part): baselines of the Gantt schedule — saved once, refused again
//! under the same name, bad files refused, unknown ids ignored, variances after items move.

use ferris_idea_core::tickets::baseline::{self, Baseline, variance_text};
use ferris_idea_core::tickets::plan_boards::schedule;
use ferris_idea_core::tickets::planning::{Day, PlanningChange};
use ferris_idea_core::tickets::{Actor, ItemChange, Kind, NewItem, Store, StoreKind};

const NOW: u64 = 1_795_000_000;

fn day(s: &str) -> Day {
    Day::parse(s).unwrap()
}

#[test]
fn a_baseline_is_saved_once_and_shows_the_variance() {
    let dir = std::env::temp_dir().join(format!("ferris-idea-baseline-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::new(dir.join("store"), StoreKind::Private);
    let ada = Actor::person("ada");
    let today = day("2026-11-20");
    let mut ids = Vec::new();
    for (title, duration) in [("design", 3), ("build", 5)] {
        let loaded = store.load();
        let mut new = NewItem::new(Kind::Task, title);
        new.planning.duration = Some(duration);
        new.depends_on = ids.iter().cloned().collect();
        let plan = store.plan_create(&loaded, new, &ada, NOW).unwrap();
        store.apply(&plan, false).unwrap();
        ids.push(plan.item.id);
    }
    let loaded = store.load();
    let s = schedule(&loaded, today);
    let b = Baseline::of("v1", today, &s).unwrap();
    assert_eq!((b.items.len(), b.finish), (2, Some(day("2026-11-28"))));
    baseline::save(store.root(), &b).unwrap();
    let again = baseline::save(store.root(), &b).unwrap_err();
    assert!(again.contains("exists already"), "{again}");
    assert_eq!(baseline::load(store.root(), "v1").unwrap(), b);
    assert!(Baseline::of("no space", today, &s).is_err());

    // Bad files: another kind, a newer format, too large; an unknown id is ignored.
    let dir_b = store.root().join(baseline::BASELINES_DIR);
    let text = b.toml();
    std::fs::write(
        dir_b.join("other.toml"),
        text.replace("work-baseline", "work-iteration"),
    )
    .unwrap();
    std::fs::write(
        dir_b.join("newer.toml"),
        text.replace("format = 1", "format = 9"),
    )
    .unwrap();
    std::fs::write(dir_b.join("big.toml"), "#".repeat(1024 * 1024 + 1)).unwrap();
    for (name, why) in [
        ("other", "not a `work-baseline`"),
        ("newer", "format"),
        ("big", "1 MiB"),
    ] {
        let err = baseline::load(store.root(), name).unwrap_err();
        assert!(err.contains(why), "{name}: {err}");
    }
    let (listed, problems) = baseline::list(store.root());
    assert_eq!((listed.len(), problems.len()), (1, 3));
    let ghost = text.replace(&ids[0], "0000000000000000000000000000ghost");
    let mut g = Baseline::parse(&ghost.replace("name = \"v1\"", "name = \"g\"")).unwrap();
    g.name = "g".into();

    // Design takes two days longer: both finish two days later than the baseline.
    let loaded = store.load();
    let change = ItemChange {
        planning: PlanningChange {
            duration: Some(Some(5)),
            ..PlanningChange::default()
        },
        ..ItemChange::default()
    };
    let p = store
        .plan_update(&loaded, &ids[0], change, &ada, NOW + 1)
        .unwrap();
    store.apply(&p, false).unwrap();
    let loaded = store.load();
    let s = schedule(&loaded, today);
    let v = baseline::variances(&b, &s);
    assert_eq!((v[&ids[0]], v[&ids[1]]), (2, 2));
    assert_eq!(variance_text(Some(2)), "2 days later than baseline");
    assert_eq!(variance_text(None), "not in baseline");
    let vg = baseline::variances(&g, &s);
    assert!(
        !vg.contains_key(&ids[0]) && vg.contains_key(&ids[1]),
        "unknown id ignored"
    );
}

/// The Gantt board's Baseline choice is a board setting, none by default (behaviour 114).
#[test]
fn the_baseline_choice_is_kept_per_workspace() {
    use ferris_idea_core::tickets::board::{
        BoardSettings, load_board_settings, save_board_settings,
    };
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-baseline-choice-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("ws");
    std::fs::create_dir_all(&root).unwrap();
    let file = dir.join("ticket-boards.toml");
    assert_eq!(BoardSettings::default().baseline, None);
    let s = BoardSettings {
        baseline: Some("sprint-1".into()),
        ..BoardSettings::default()
    };
    save_board_settings(&file, &root, &s).unwrap();
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("baseline = \"sprint-1\"")
    );
    assert_eq!(
        load_board_settings(&file, &root).0.baseline.as_deref(),
        Some("sprint-1")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
