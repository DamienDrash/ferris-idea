//! Window checks of the Cockpit tool window (`SPEC-0351` v2 AK-9): the action shows it with the
//! chosen tiles in the saved order, a value with its sparkline, a hint and a "Not enough data"
//! tile; the selected tile's detail; Customize saves the choice beside the grant file. The tiles
//! come from a fake source; nothing is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_core::cockpit_settings::{self, CockpitSettings};
use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::{CockpitRequest, CockpitToolView, WorkbenchView, set_cockpit_source};
use gpui::{Entity, TestAppContext, VisualTestContext, px};
use serde_json::{Value, json};

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-cockpit-win-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// Answers the saved tiles in their order, as `project_cockpit` would: flow with a value, a
/// series and a crossed WIP threshold; build without enough data; git with a value.
fn fake(request: &CockpitRequest) -> Value {
    let file = cockpit_settings::cockpit_file(&request.settings.join(ferris_idea_core::GRANT_FILE));
    let (saved, _) = cockpit_settings::load(&file, &request.root);
    let all = |id: &str| match id {
        "flow" => json!({"id": "flow", "title": "Flow", "status": "ok",
            "values": {"throughput": 6, "wip": [{"key": "W-1"}, {"key": "W-2"}, {"key": "W-3"}]},
            "definition": {"throughput": "items that reached done in the period"},
            "sources": [{"kind": "tickets", "path": "work items", "time": 1_795_000_000}],
            "series": [{"week_start": 1, "throughput": 1}, {"week_start": 2, "throughput": null},
                       {"week_start": 3, "throughput": 5}]}),
        "build" => json!({"id": "build", "title": "Build health", "status": "not_enough_data",
            "reason": "no build history is kept yet", "values": {}, "definition": {},
            "sources": []}),
        _ => json!({"id": "git", "title": "Git", "status": "ok",
            "values": {"commits_in_period": 12}, "definition": {}, "sources": []}),
    };
    let ids: Vec<String> = if saved.tiles.is_empty() {
        vec!["flow".into(), "build".into(), "git".into()]
    } else {
        saved.tiles.clone()
    };
    json!({
        "tiles": ids.iter().map(|id| all(id)).collect::<Vec<_>>(),
        "hints": [{"tile": "flow", "value": "wip", "text": "Flow: wip 3 is above 2"}],
    })
}

fn settle(tool: &Entity<CockpitToolView>, cx: &mut VisualTestContext) {
    for _ in 0..50 {
        cx.run_until_parked();
        if tool.read_with(cx, |t, _| t.model().computed()) {
            break;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
    }
}

fn ids(tool: &Entity<CockpitToolView>, cx: &mut VisualTestContext) -> Vec<String> {
    tool.read_with(cx, |t, _| {
        t.model().tiles().iter().map(|t| t.id.clone()).collect()
    })
}

/// SPEC-0351 v2 AK-9.
#[gpui::test]
fn the_cockpit_window_shows_values_a_hint_and_not_enough_data(cx: &mut TestAppContext) {
    set_cockpit_source(fake);
    let root = temp("root");
    let settings = temp("settings");
    let file = cockpit_settings::cockpit_file(&settings.join(ferris_idea_core::GRANT_FILE));
    let choice = CockpitSettings {
        tiles: vec!["build".into(), "flow".into()],
        ..Default::default()
    };
    cockpit_settings::save(&file, &root, &choice).unwrap();
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update(cx, |b, _| b.use_cockpit_settings(settings.clone()));

    assert_eq!(ToolWindow::from_id("cockpit"), Some(ToolWindow::Cockpit));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Cockpit", window, cx)
    });
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::Cockpit)));
    let tool = bench
        .read_with(cx, |b, _| b.cockpit_tool())
        .expect("the Cockpit window");
    settle(&tool, cx);

    // The saved order; a tile without enough data says why; a value with its series and hint.
    assert_eq!(ids(&tool, cx), ["build", "flow"]);
    let tiles = tool.read_with(cx, |t, _| t.model().tiles().to_vec());
    assert_eq!(
        tiles[0].label(),
        "Build health: Not enough data",
        "{tiles:?}"
    );
    assert_eq!(
        tiles[0].reason.as_deref(),
        Some("no build history is kept yet")
    );
    assert_eq!(tiles[1].main.as_deref(), Some("6 done, WIP 3"));
    assert_eq!(tiles[1].series.len(), 3);
    assert_eq!(tiles[1].hints, ["Flow: wip 3 is above 2"]);
    assert_eq!(
        tiles[1].label(),
        "Flow: 6 done, WIP 3. Flow: wip 3 is above 2"
    );

    // Selecting a tile shows its values, definition and sources as plain text.
    tool.update(cx, |t, cx| t.select(1, cx));
    let detail = tool.read_with(cx, |t, _| {
        ferris_idea_workbench::cockpit_model::detail(t.model().selected_tile().unwrap())
    });
    let heads: Vec<&str> = detail.iter().map(|d| d.0).collect();
    assert_eq!(heads, ["Hints", "Values", "Definition", "Sources"]);
    assert_eq!(detail[3].1, ["tickets: work items (read at 1795000000)"]);

    // Customize: showing Git saves the choice beside the grant file and computes again.
    tool.update(cx, |t, cx| {
        t.set_customizing(true, cx);
        t.toggle_tile("git", cx);
    });
    cx.run_until_parked();
    let (saved, _) = cockpit_settings::load(&file, &root);
    assert_eq!(saved.tiles, ["build", "flow", "git"]);
    settle(&tool, cx);
    for _ in 0..20 {
        if ids(&tool, cx).len() == 3 {
            break;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
    }
    assert_eq!(ids(&tool, cx), ["build", "flow", "git"]);
    assert!(
        !root.join("cockpit.toml").exists(),
        "nothing in the workspace"
    );

    // The action hides it again.
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Cockpit", window, cx)
    });
    cx.run_until_parked();
    assert!(!bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::Cockpit)));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}
