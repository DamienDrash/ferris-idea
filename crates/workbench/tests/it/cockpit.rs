//! Window checks of the Cockpit tool window (`SPEC-0351` v2 AK-9): the action shows it with the
//! chosen tiles in the saved order, a value with its sparkline, a hint and a "Not enough data"
//! tile; the selected tile's detail; Customize saves the choice beside the grant file; v4 AK-12:
//! Customize moves tiles and sets thresholds. The tiles come from a fake source; nothing is drawn
//! on a screen.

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

/// Answers the saved tiles in their order, as `project_cockpit` would: flow with a value and a
/// series; build without enough data; git with a value; the hints of the saved thresholds.
fn fake(request: &CockpitRequest) -> Value {
    // A portfolio row: values, an empty value with its reason and a hint (SPEC-0351 v6).
    if request.portfolio_as_of.is_some() {
        let name = request.root.file_name().unwrap().to_string_lossy();
        return json!({"project": name, "hints": 1,
            "values": {"tests.green_share": 0.5, "flow.wip": 3},
            "reasons": {"coverage.line_coverage_percent": "no coverage report was found"}});
    }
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
    let tiles: Vec<Value> = ids.iter().map(|id| all(id)).collect();
    let hints = cockpit_settings::hints(&tiles, &saved.thresholds);
    json!({"tiles": tiles, "hints": hints})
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
    let mut choice = CockpitSettings {
        tiles: vec!["build".into(), "flow".into()],
        ..Default::default()
    };
    choice.thresholds.insert(
        "flow.wip".into(),
        cockpit_settings::Threshold {
            min: None,
            max: Some(2.0),
        },
    );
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

/// SPEC-0351 v4 AK-12: Customize moves a tile down and up and the order is saved and shown; a
/// threshold set in its row is saved and gives its hint after the computation; a wrong number is
/// named and nothing is saved.
#[gpui::test]
fn customize_orders_the_tiles_and_sets_thresholds(cx: &mut TestAppContext) {
    use ferris_idea_workbench::cockpit_model::Bound;
    set_cockpit_source(fake);
    let root = temp("order-root");
    let settings = temp("order-settings");
    let file = cockpit_settings::cockpit_file(&settings.join(ferris_idea_core::GRANT_FILE));
    let choice = CockpitSettings {
        tiles: vec!["flow".into(), "build".into(), "git".into()],
        ..Default::default()
    };
    cockpit_settings::save(&file, &root, &choice).unwrap();
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update(cx, |b, _| b.use_cockpit_settings(settings.clone()));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Cockpit", window, cx)
    });
    let tool = bench
        .read_with(cx, |b, _| b.cockpit_tool())
        .expect("the Cockpit window");
    settle(&tool, cx);
    assert_eq!(ids(&tool, cx), ["flow", "build", "git"]);

    let shown = |tool: &Entity<CockpitToolView>, cx: &mut VisualTestContext, want: &[&str]| {
        for _ in 0..30 {
            if ids(tool, cx) == want {
                return;
            }
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(100));
            cx.run_until_parked();
        }
        assert_eq!(ids(tool, cx), want);
    };
    tool.update(cx, |t, cx| {
        t.set_customizing(true, cx);
        t.move_tile("flow", false, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        cockpit_settings::load(&file, &root).0.tiles,
        ["build", "flow", "git"]
    );
    shown(&tool, cx, &["build", "flow", "git"]);
    tool.update(cx, |t, cx| t.move_tile("git", true, cx));
    cx.run_until_parked();
    assert_eq!(
        cockpit_settings::load(&file, &root).0.tiles,
        ["build", "git", "flow"]
    );
    shown(&tool, cx, &["build", "git", "flow"]);

    // A wrong number is named and nothing is saved.
    tool.update(cx, |t, cx| {
        t.set_threshold_bound("flow.wip", Bound::Max, cx);
        t.set_threshold_text("flow.wip", "-3", cx);
        t.apply_thresholds(cx);
    });
    cx.run_until_parked();
    let problem = tool.read_with(cx, |t, _| t.threshold_problem().map(str::to_owned));
    assert!(
        problem
            .as_deref()
            .is_some_and(|p| p.contains("flow.wip") && p.contains("below 0")),
        "{problem:?}"
    );
    assert!(cockpit_settings::load(&file, &root).0.thresholds.is_empty());

    // A right one is saved and gives its hint on the tile.
    tool.update(cx, |t, cx| {
        t.set_threshold_text("flow.wip", "1", cx);
        t.apply_thresholds(cx);
    });
    cx.run_until_parked();
    assert!(tool.read_with(cx, |t, _| t.threshold_problem().is_none()));
    let saved = cockpit_settings::load(&file, &root).0;
    assert_eq!(saved.thresholds["flow.wip"].max, Some(1.0));
    let mut hints = Vec::new();
    for _ in 0..30 {
        hints = tool.read_with(cx, |t, _| {
            t.model()
                .tiles()
                .iter()
                .find(|t| t.id == "flow")
                .map(|t| t.hints.clone())
                .unwrap_or_default()
        });
        if !hints.is_empty() {
            break;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
    }
    assert_eq!(hints, ["Flow: wip 3 is above 1"]);

    // v5 behaviour 32: the Budget row names a wrong currency and saves nothing; a right budget
    // is saved, shown, and removed again.
    use ferris_idea_core::cockpit_settings::BudgetPeriod;
    tool.update(cx, |t, cx| {
        t.set_budget_text("12.50", "eur", cx);
        t.apply_budget(cx);
    });
    cx.run_until_parked();
    let problem = tool.read_with(cx, |t, _| t.budget_problem().map(str::to_owned));
    assert!(
        problem.as_deref().is_some_and(|p| p.contains("`eur`")),
        "{problem:?}"
    );
    assert_eq!(cockpit_settings::load(&file, &root).0.budget, None);
    tool.update(cx, |t, cx| {
        t.set_budget_text("12.50", "EUR", cx);
        t.set_budget_period(BudgetPeriod::Week, cx);
        t.apply_budget(cx);
    });
    cx.run_until_parked();
    assert!(tool.read_with(cx, |t, _| t.budget_problem().is_none()));
    let budget = cockpit_settings::load(&file, &root).0.budget.unwrap();
    assert_eq!(
        (budget.amount, budget.currency.as_str(), budget.period),
        (12.5, "EUR", BudgetPeriod::Week)
    );
    // The thresholds saved before stay.
    assert_eq!(
        cockpit_settings::load(&file, &root).0.thresholds["flow.wip"].max,
        Some(1.0)
    );
    tool.update(cx, |t, cx| t.remove_budget(cx));
    cx.run_until_parked();
    assert_eq!(cockpit_settings::load(&file, &root).0.budget, None);
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0351 v4 AK-14 (window): Export › Copy as Markdown and Copy as CSV put the cockpit as
/// computed on the clipboard, without the sources' paths; Save writes the chosen file.
#[gpui::test]
fn export_copies_the_cockpit(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::export::Format;
    set_cockpit_source(fake);
    let root = temp("export-root");
    let settings = temp("export-settings");
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update(cx, |b, _| b.use_cockpit_settings(settings.clone()));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Cockpit", window, cx)
    });
    let tool = bench
        .read_with(cx, |b, _| b.cockpit_tool())
        .expect("the Cockpit window");
    settle(&tool, cx);
    tool.update(cx, |t, cx| t.copy_export(Format::Markdown, cx));
    let md = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .expect("Markdown on the clipboard");
    assert!(md.starts_with("# Project cockpit\n"), "{md}");
    assert!(
        md.contains("## Values") && md.contains("| flow | throughput | 6 |"),
        "{md}"
    );
    assert!(md.contains("## Not enough data") && md.contains("no build history is kept yet"));
    assert!(!md.contains("work items"), "no source: {md}");
    tool.update(cx, |t, cx| t.copy_export(Format::Csv, cx));
    let csv = cx.read_from_clipboard().and_then(|c| c.text()).unwrap();
    assert!(
        csv.starts_with("Values\r\ntile,value,the value,definition\r\n"),
        "{csv}"
    );
    let target = settings.join("cockpit.md");
    tool.update(cx, |t, cx| t.save_export_to(Format::Markdown, &target, cx));
    assert_eq!(std::fs::read_to_string(&target).unwrap(), md);
    assert!(
        tool.read_with(cx, |t, _| t.export_info().map(str::to_owned))
            .is_some_and(|i| i.starts_with("Saved the cockpit as Markdown"))
    );
    // Save as PDF… writes the same tables as a PDF of text pages (SPEC-0352 v9 behaviour 129).
    let pdf = settings.join("cockpit.pdf");
    tool.update(cx, |t, cx| t.save_pdf_to(&pdf, cx));
    let bytes = std::fs::read(&pdf).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4"));
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("Project cockpit") && !text.contains("/JavaScript"));
    assert!(
        tool.read_with(cx, |t, _| t.export_info().map(str::to_owned))
            .is_some_and(|i| i.starts_with("Saved the cockpit as PDF ("))
    );
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0351 v6 AK-21: Portfolio shows the rows, Add This Project and Remove change the saved list,
/// and Export › Copy as Markdown holds the table without paths.
#[gpui::test]
fn the_portfolio_lists_the_projects(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::export::Format;
    set_cockpit_source(fake);
    let root = temp("portfolio-root");
    let other = temp("portfolio-other");
    let settings = temp("portfolio-settings");
    let file = cockpit_settings::cockpit_file(&settings.join(ferris_idea_core::GRANT_FILE));
    cockpit_settings::save_portfolio(&file, std::slice::from_ref(&other)).unwrap();
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update(cx, |b, _| b.use_cockpit_settings(settings.clone()));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Cockpit", window, cx)
    });
    let tool = bench
        .read_with(cx, |b, _| b.cockpit_tool())
        .expect("the Cockpit window");
    settle(&tool, cx);

    tool.update(cx, |t, cx| t.show_portfolio(true, cx));
    cx.run_until_parked();
    let rows = |tool: &Entity<CockpitToolView>, cx: &mut VisualTestContext| {
        tool.read_with(cx, |t, _| t.portfolio().unwrap().clone())
    };
    let pf = rows(&tool, cx);
    assert_eq!(pf.projects, std::slice::from_ref(&other));
    assert_eq!(pf.rows[0].as_ref().unwrap()["hints"], 1, "{pf:?}");

    // Add This Project: saved at once, a row more.
    tool.update(cx, |t, cx| t.add_this_project(cx));
    cx.run_until_parked();
    assert_eq!(
        cockpit_settings::load_portfolio(&file),
        [other.clone(), root.clone()]
    );
    let pf = rows(&tool, cx);
    assert_eq!(pf.rows.len(), 2);
    assert!(pf.rows.iter().all(Option::is_some), "{pf:?}");

    // Export › Copy as Markdown: the table with folder names, no path.
    tool.update(cx, |t, cx| t.copy_export(Format::Markdown, cx));
    let md = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .expect("Markdown on the clipboard");
    assert!(md.starts_with("# Portfolio\n"), "{md}");
    let other_name = other.file_name().unwrap().to_string_lossy().into_owned();
    assert!(md.contains(&format!("| {other_name} | 0.5 |")), "{md}");
    assert!(md.contains("no coverage report was found"), "{md}");
    assert!(
        !md.contains(&*settings.parent().unwrap().to_string_lossy()),
        "{md}"
    );

    // Remove on the selected row.
    tool.update(cx, |t, cx| {
        t.select_portfolio_row(0, cx);
        t.remove_selected_project(cx);
    });
    cx.run_until_parked();
    assert_eq!(
        cockpit_settings::load_portfolio(&file),
        std::slice::from_ref(&root)
    );
    assert_eq!(rows(&tool, cx).projects, std::slice::from_ref(&root));

    // The tiles again.
    tool.update(cx, |t, cx| t.show_portfolio(false, cx));
    assert!(tool.read_with(cx, |t, _| t.portfolio().is_none()));
    for dir in [&root, &other, &settings] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// SPEC-0374 v2 AK-4: the Agents button shows the register of the project's records instead of
/// the tiles: a row per agent with "no data" where nothing was recorded, the selected row's
/// reasons, and the records the figures come from; the portfolio and the register replace each
/// other.
#[gpui::test]
fn the_agent_register_shows_measured_rows_and_their_sources(cx: &mut TestAppContext) {
    use ferris_idea_core::session_history::{Event, Retention, SessionWriter, history_dir};
    use ferris_idea_vcs::change_set::{self as cs, ChangeSet, Meta};
    use ferris_idea_workbench::{NO_DATA, row_cells};
    set_cockpit_source(fake);
    let root = temp("register-root");
    let settings = temp("register-settings");
    let now = ferris_idea_core::session_history::now_ms();
    let dir = history_dir(&settings.join(ferris_idea_core::GRANT_FILE));
    let mut w = SessionWriter::start(
        &dir,
        &root,
        "hosted agent claude-1",
        now - 60_000,
        Retention::default(),
    )
    .unwrap();
    for (i, ms) in [100, 300, 500].into_iter().enumerate() {
        let e = Event::Turn {
            turn: i as u64 + 1,
            prompt_chars: 5,
            duration_ms: ms,
            stop_reason: "end_turn".into(),
            cost_unknown: false,
        };
        w.record(e, now - 50_000 + i as u64).unwrap();
    }
    drop(w);
    let meta = Meta {
        agent: "codex".into(),
        ..Meta::default()
    };
    let mut set = ChangeSet::new("s", &root.display().to_string(), meta, None);
    set.events = vec![cs::Event {
        time: now - 30_000,
        action: "edit".into(),
        agent: "codex".into(),
        files: vec!["a.txt".into()],
    }];
    cs::Store::of(&root).create(&mut set).unwrap();

    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update(cx, |b, _| b.use_cockpit_settings(settings.clone()));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Cockpit", window, cx)
    });
    let tool = bench
        .read_with(cx, |b, _| b.cockpit_tool())
        .expect("the Cockpit window");
    settle(&tool, cx);

    tool.update(cx, |t, cx| t.show_portfolio(true, cx));
    tool.update(cx, |t, cx| t.show_register(true, cx));
    assert!(
        tool.read_with(cx, |t, _| t.portfolio().is_none()),
        "one replaces the other"
    );
    for _ in 0..100 {
        cx.run_until_parked();
        if tool.read_with(cx, |t, _| {
            t.register().and_then(|r| r.answer.clone()).is_some()
        }) {
            break;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(50));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let answer = tool
        .read_with(cx, |t, _| t.register().and_then(|r| r.answer.clone()))
        .expect("the register is computed");
    let rows: Vec<Vec<String>> = answer["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(row_cells)
        .collect();
    assert_eq!(
        rows,
        [
            vec!["claude", "1", "0.3 s", "0.5 s", "0", "0", NO_DATA, NO_DATA],
            vec![
                "codex", NO_DATA, NO_DATA, NO_DATA, NO_DATA, NO_DATA, NO_DATA, NO_DATA
            ],
        ]
    );
    tool.update(cx, |t, cx| t.select_register_row(1, cx));
    let detail = tool.read_with(cx, |t, _| {
        let r = t.register().unwrap();
        ferris_idea_workbench::row_detail(
            &r.answer.as_ref().unwrap()["agents"][r.selected.unwrap()],
        )
    });
    assert!(
        detail.contains(&"Runtime: no session recorded in the period (session history)".to_owned()),
        "{detail:?}"
    );
    let sources = ferris_idea_workbench::source_lines(&answer);
    assert!(sources[0].starts_with("session history: "), "{sources:?}");
    assert!(sources[1].starts_with("change sets: "), "{sources:?}");
    // The window drew it.
    cx.run_until_parked();
    tool.update(cx, |t, cx| t.show_register(false, cx));
    assert!(tool.read_with(cx, |t, _| t.register().is_none()));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}
