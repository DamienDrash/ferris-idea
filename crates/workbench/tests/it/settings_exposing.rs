//! Settings rows that lower security ask in the row before they switch on (`SPEC-0388` AK-8,
//! behaviour 48), by clicks alone and by keys alone, from the page and from a search hit.

#![cfg(target_os = "macos")]

use ferris_idea_containers::devcontainer::{HARDENING_FILE, read_switches};
use ferris_idea_core::IdeSettings;
use ferris_idea_uidriver::tree::{Effect, Reserved};
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::settings_outside::McpHttpProblem;
use gpui::{TestAppContext, VisualTestContext};

use super::ai_assistant_handtests::{click, keys, note, settings, type_text};
use super::settings_ai_buttons::{Bench, dialog, focused, shown};
use ferris_idea_core::advanced_settings::ADVANCED;

const KEEP: &str = "settings-exposes-keep";
const TURN_ON: &str = "settings-exposes-turn-on";

fn ide(bench: &Bench, cx: &mut VisualTestContext) -> IdeSettings {
    settings(bench, cx).read_with(cx, |v, _| v.ide().clone())
}

/// Switches row `row` with the test id `id` on, asked by a click and by Space, kept off by every
/// answer that is not Turn On; `on` reads the value.
fn asks(
    bench: &Bench,
    cx: &mut VisualTestContext,
    row: usize,
    id: &str,
    on: &dyn Fn(&mut VisualTestContext) -> bool,
) {
    // Off without a question.
    if on(cx) {
        click(cx, id);
        assert!(shown(cx, KEEP).is_none(), "{id}: off asks nothing");
    }
    assert!(!on(cx), "{id}");

    // By clicks alone. Pressed again, it still only asks.
    for _ in 0..2 {
        click(cx, id);
        assert!(!on(cx), "{id} only asks");
        assert_eq!(focused(cx), KEEP);
    }
    assert_eq!(
        shown(cx, TURN_ON).expect(id),
        (Some(vec![Effect::Trust]), Some(Reserved::Settings)),
        "the person's own"
    );
    click(cx, KEEP);
    assert!(!on(cx) && shown(cx, KEEP).is_none(), "{id}");
    click(cx, id);
    click(cx, TURN_ON);
    assert!(on(cx), "{id} by click");
    let said = note(bench, cx);
    assert!(said.contains(" is on. Exposes: "), "{id}: {said}");
    click(cx, id);
    assert!(!on(cx), "{id}: off at once");

    // By keys alone: a repeated Space or Enter, Escape and leaving the row keep it off.
    settings(bench, cx).update(cx, |v, cx| v.select_row(row, cx));
    for no in [
        "space space",
        "enter enter",
        "space escape",
        "space right escape",
        "enter right left enter",
        "space right down",
    ] {
        settings(bench, cx).update(cx, |v, cx| v.select_row(row, cx));
        keys(cx, no);
        assert!(!on(cx), "{id}: {no}");
        assert!(shown(cx, KEEP).is_none(), "{id}: {no}");
        assert!(bench.read_with(cx, |b, _| b.settings_dialog()).is_some());
    }
    settings(bench, cx).update(cx, |v, cx| v.select_row(row, cx));
    keys(cx, "space right");
    assert_eq!(focused(cx), TURN_ON);
    keys(cx, "enter");
    assert!(on(cx), "{id} by keys");
    assert_eq!(focused(cx), id);
}

#[gpui::test]
fn the_ai_pages_doors_ask_first(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("exposing-ai", Page::Ai, cx);
    let b = bench.clone();
    asks(&bench, cx, 0, "settings-ai-0", &|cx| ide(&b, cx).ai.enabled);
    let _ = std::fs::remove_dir_all(&base);
}

/// The two switches that let agents in from outside (`SPEC-0388` behaviours 4, 50 and 64, AK-10):
/// each asks, and the file its line names is the one that changed; the rights stay as they are.
#[gpui::test]
fn the_outside_switches_ask_and_name_their_file(cx: &mut TestAppContext) {
    use ferris_idea_core::{GRANT_FILE, Grant, IdeSettings, add_grant, load_ide_settings};
    use ferris_idea_workbench::semantics;
    let (base, bench, cx) = dialog("exposing-outside", Page::AgentRights, cx);
    let (file, grants) = (
        base.join("settings/settings.toml"),
        base.join("settings").join(GRANT_FILE),
    );
    add_grant(&grants, &base.join("ws"), Grant::Ui).unwrap();
    let rights = std::fs::read(&grants).unwrap();
    let b = bench.clone();
    let named = |cx: &mut VisualTestContext, id: &str| {
        focused(cx);
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).unwrap();
            let n = tree.iter().find(|n| n.test_id() == Some(id)).expect(id);
            n.name().unwrap().to_owned()
        })
    };
    type Read = fn(&IdeSettings) -> bool;
    let switches: [(&str, usize, Read); 2] = [
        ("settings-outside-mcp", 22, |s| s.mcp.http),
        ("settings-outside-window", 23, |s| s.ui.driver.external),
    ];
    for (id, row, read) in switches {
        asks(&bench, cx, row, id, &|cx| read(&ide(&b, cx)));
        assert!(read(&load_ide_settings(&file)), "{id} is in settings.toml");
        let help = named(cx, &format!("{id}-help"));
        assert!(help.ends_with(" · Kept in settings.toml"), "{help}");
        assert!(note(&bench, cx).contains(" is on. Exposes: "));
        let status = settings(&bench, cx).read_with(cx, |v, cx| v.status_text(cx).0);
        assert!(status.contains("saved in settings.toml"), "{status}");
    }
    assert_eq!(std::fs::read(&grants).unwrap(), rights, "no right changed");
    // Delete takes rights back and is nothing of a switch.
    keys(cx, "delete");
    assert!(ide(&bench, cx).ui.driver.external);
    assert_eq!(std::fs::read(&grants).unwrap(), rights);
    // The page's Reset closes both.
    assert!(shown(cx, "settings-restore-defaults").is_some());
    click(cx, "settings-restore-defaults");
    click(cx, "settings-reset-page");
    let now = load_ide_settings(&file);
    assert!(!now.mcp.http && !now.ui.driver.external);
    assert_eq!(std::fs::read(&grants).unwrap(), rights);
    let _ = std::fs::remove_dir_all(&base);
}

/// AK-15: neither a click nor a key of a program switches one of them on, nor the person's Enter on
/// an answer a program went to.
#[gpui::test]
fn no_program_switches_the_outside_switches_on(cx: &mut TestAppContext) {
    use ferris_idea_core::load_ide_settings;
    use ferris_idea_workbench::semantics::synthesizing;
    let (base, bench, cx) = dialog("exposing-program", Page::AgentRights, cx);
    let file = base.join("settings/settings.toml");
    for (id, row) in [
        ("settings-outside-mcp", 22),
        ("settings-outside-window", 23),
    ] {
        let off = |cx: &mut VisualTestContext, by: &str| {
            for now in [ide(&bench, cx), load_ide_settings(&file)] {
                assert!(!now.mcp.http && !now.ui.driver.external, "{id}: {by}");
            }
        };
        synthesizing(|| click(cx, id));
        off(cx, "a click on the switch");
        assert!(shown(cx, TURN_ON).is_some(), "{id} asks");
        synthesizing(|| click(cx, TURN_ON));
        off(cx, "a click on Turn On");
        keys(cx, "escape");
        for strokes in ["space right enter", "enter right space"] {
            settings(&bench, cx).update(cx, |v, cx| v.select_row(row, cx));
            synthesizing(|| cx.simulate_keystrokes(strokes));
            off(cx, strokes);
            keys(cx, "enter");
            off(cx, "the person's Enter after a program's keys");
            keys(cx, "escape");
            if bench.read_with(cx, |b, _| b.settings_dialog()).is_none() {
                bench.update_in(cx, |b, window, cx| {
                    b.open_settings(Page::AgentRights, window, cx)
                });
            }
        }
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui::test]
fn version_control_asks_first_and_undo_takes_it_back(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("exposing-vcs", Page::VersionControl, cx);
    let b = bench.clone();
    asks(&bench, cx, 1, "settings-vcs-1", &|cx| {
        ide(&b, cx).vcs.allow_force_push
    });
    asks(&bench, cx, 3, "settings-vcs-3", &|cx| {
        ide(&b, cx).git.ssh.allow_classic_kex_for_azure_devops
    });
    asks(&bench, cx, 4, "settings-vcs-4", &|cx| {
        ide(&b, cx).ssh.allow_own_proxy_command
    });
    click(cx, "settings-undo");
    assert!(!ide(&bench, cx).ssh.allow_own_proxy_command);

    // Another row takes the keys: the question is over, nothing was switched.
    click(cx, "settings-vcs-4");
    click(cx, "settings-vcs-1");
    assert!(shown(cx, KEEP).is_none());
    assert!(!ide(&bench, cx).ssh.allow_own_proxy_command);
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui::test]
fn dev_containers_ask_first(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("exposing-devc", Page::DevContainers, cx);
    let (file, root) = (base.join("settings").join(HARDENING_FILE), base.join("ws"));
    let read = || read_switches(&file, &root);
    asks(&bench, cx, 0, "settings-devc-0", &|_| read().debugger);
    asks(&bench, cx, 1, "settings-devc-1", &|_| read().sudo);
    let _ = std::fs::remove_dir_all(&base);
}

/// Undo takes one switch of Dev Containers back, by click and by keys, and leaves the other one
/// (`SPEC-0388` behaviours 20 and 48).
#[gpui::test]
fn undo_takes_a_switch_of_dev_containers_back(cx: &mut TestAppContext) {
    use ferris_idea_containers::devcontainer::write_switches;
    let (base, bench, cx) = dialog("exposing-devc-undo", Page::DevContainers, cx);
    let (file, root) = (base.join("settings").join(HARDENING_FILE), base.join("ws"));
    let read = || read_switches(&file, &root);
    click(cx, "settings-devc-0");
    click(cx, TURN_ON);
    let said = settings(&bench, cx).read_with(cx, |v, cx| v.status_text(cx).0);
    assert!(
        said.contains(" is now on (was off), saved in devcontainer-hardening.json · ")
            && said.contains(" is on. Exposes: "),
        "{said}"
    );
    assert_eq!(
        shown(cx, "settings-undo").expect("Undo").0,
        Some(vec![Effect::Trust]),
        "not a program's"
    );
    // Somebody else switches the other one meanwhile.
    let mut both = read();
    both.sudo = true;
    write_switches(&file, &root, both).unwrap();
    click(cx, "settings-undo");
    assert!(!read().debugger && read().sudo);
    assert_eq!(focused(cx), "settings-devc-0");
    assert!(note(&bench, cx).starts_with("Undone: "));

    // Switched off at once, and back by keys: Tab goes to Undo.
    settings(&bench, cx).update(cx, |v, cx| v.select_row(1, cx));
    keys(cx, "space");
    assert!(!read().sudo);
    for _ in 0..8 {
        if focused(cx) == "settings-undo" {
            break;
        }
        keys(cx, "tab");
    }
    keys(cx, "enter");
    assert!(read().sudo, "{}", focused(cx));
    assert_eq!(focused(cx), "settings-devc-1");
    let _ = std::fs::remove_dir_all(&base);
}

/// The ids of the page shown that start with `prefix`, and the texts of their nodes.
fn texts(cx: &mut VisualTestContext, prefix: &str) -> Vec<(String, String)> {
    use ferris_idea_workbench::semantics;
    focused(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        tree.iter()
            .filter_map(|n| {
                let row = n.test_id()?.strip_prefix(prefix)?;
                Some((row.to_owned(), n.name()?.to_owned()))
            })
            .collect()
    })
}

/// Behaviours 47 and 52: every row of the table "Lowers security" has the badge and says what it
/// exposes, on or off; the two that are on by default say why.
#[gpui::test]
fn every_row_that_lowers_security_says_so(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("exposing-badges", Page::Ai, cx);
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-endpoint");
    click(cx, "settings-ai-9");
    click(cx, "settings-ai-completion-uses-other");
    let report = ADVANCED
        .iter()
        .position(|a| a.key == "database.report_url")
        .unwrap();
    let report = report.to_string();
    let mut all = 0;
    for (page, rows, why) in [
        (Page::Ai, vec!["0", "10", "14", "17"], vec![]),
        (Page::AgentRights, vec!["22", "23"], vec![]),
        (Page::VersionControl, vec!["1", "3", "4"], vec!["1", "3"]),
        (Page::DevContainers, vec!["0", "1"], vec![]),
        (Page::Advanced, vec![report.as_str()], vec![]),
        (Page::Editor, vec![], vec![]),
        (Page::TrustedLocations, vec![], vec![]),
    ] {
        if page != Page::Ai {
            settings(&bench, cx).update(cx, |v, cx| v.show(page, cx));
        }
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v
        };
        let want = sorted(rows.iter().map(|r| (*r).to_owned()).collect());
        let badges = texts(cx, "settings-lowers-security-");
        assert!(badges.iter().all(|(_, t)| t == "Lowers security"));
        let badges = sorted(badges.into_iter().map(|(r, _)| r).collect());
        assert_eq!(badges, want, "{page:?}");
        let said = texts(cx, "settings-exposes-");
        assert!(said.iter().all(|(_, t)| t.starts_with("Exposes: ")));
        assert_eq!(sorted(said.into_iter().map(|(r, _)| r).collect()), want);
        let on = texts(cx, "settings-why-on-");
        assert!(
            on.iter()
                .all(|(_, t)| t.starts_with("On by default. Why on: "))
        );
        assert_eq!(on.into_iter().map(|(r, _)| r).collect::<Vec<_>>(), why);
        all += want.len();
    }
    assert_eq!(all, 12, "the rows of the table without the agent rights");
    let _ = std::fs::remove_dir_all(&base);
}

/// Types `text` into the field with the test id `id` in place of what it holds.
fn retype(cx: &mut VisualTestContext, id: &str, text: &str) {
    click(cx, id);
    keys(cx, "cmd-a backspace");
    type_text(cx, text);
}

/// A new endpoint asks before anything goes to it, by clicks and by keys; what was typed is not
/// lost, and typing on ends the question (behaviour 48). Nothing listens on the port.
#[gpui::test]
fn a_new_endpoint_asks_first(cx: &mut TestAppContext) {
    const ONE: &str = "http://127.0.0.1:9/one";
    const TWO: &str = "http://127.0.0.1:9/two";
    let (base, bench, cx) = dialog("exposing-endpoint", Page::Ai, cx);
    // The fields are shown once an API is chosen; they go again with the last address.
    let show_fields = |cx: &mut VisualTestContext| {
        click(cx, "settings-ai-1");
        click(cx, "settings-ai-chat-uses-endpoint");
        click(cx, "settings-ai-9");
        click(cx, "settings-ai-completion-uses-other");
    };
    for (label, completion) in [("Endpoint", false), ("Completion endpoint", true)] {
        let b = bench.clone();
        let saved = move |cx: &mut VisualTestContext| {
            let ai = ide(&b, cx).ai;
            if completion {
                ai.completion_endpoint
            } else {
                ai.endpoint
            }
        };
        let field = format!("settings-ai-field-{label}");
        let apply = format!("settings-ai-apply-{label}");
        let unsaved = format!("settings-ai-unsaved-{label}");

        // By clicks.
        show_fields(cx);
        retype(cx, &field, ONE);
        click(cx, &apply);
        assert_eq!(saved(cx), "", "{label} only asks");
        assert_eq!(focused(cx), KEEP);
        let (_, said) = texts(cx, "settings-exposes")
            .into_iter()
            .find(|(id, _)| id.is_empty())
            .expect("the question");
        assert!(
            said.starts_with("Exposes: ") && said.ends_with(ONE),
            "{said}"
        );
        assert_eq!(
            shown(cx, TURN_ON).expect(label),
            (Some(vec![Effect::Trust]), Some(Reserved::Settings))
        );
        click(cx, KEEP);
        assert_eq!(saved(cx), "");
        assert!(
            shown(cx, KEEP).is_none() && shown(cx, &unsaved).is_some(),
            "kept as typed, not applied"
        );
        click(cx, &apply);
        click(cx, TURN_ON);
        assert_eq!(saved(cx), ONE);
        let said = note(&bench, cx);
        assert!(
            said.starts_with("Exposes: ") && said.contains(ONE),
            "{said}"
        );
        click(cx, "settings-undo");
        assert_eq!(saved(cx), "");

        // By keys: Escape keeps the old address, typing on ends the question.
        show_fields(cx);
        retype(cx, &field, TWO);
        keys(cx, "enter escape");
        assert_eq!(saved(cx), "");
        assert!(bench.read_with(cx, |b, _| b.settings_dialog()).is_some());
        keys(cx, "enter enter enter");
        assert_eq!(saved(cx), "", "Enter on Do Not Use");
        click(cx, &apply);
        assert!(shown(cx, KEEP).is_some());
        click(cx, &field);
        type_text(cx, "x");
        assert!(shown(cx, KEEP).is_none(), "another address now");
        keys(cx, "backspace enter right enter");
        assert_eq!(saved(cx), TWO);

        // Emptying opens nothing.
        click(cx, &field);
        keys(cx, "cmd-a backspace enter");
        assert_eq!(saved(cx), "");
        assert!(shown(cx, KEEP).is_none());
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// "Apply and Close" asks about each new address first and closes once they are taken.
#[gpui::test]
fn apply_and_close_asks_about_new_addresses(cx: &mut TestAppContext) {
    const CHAT: &str = "http://127.0.0.1:9/chat";
    const CODE: &str = "http://127.0.0.1:9/code";
    let (base, bench, cx) = dialog("exposing-close", Page::Ai, cx);
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-endpoint");
    click(cx, "settings-ai-9");
    click(cx, "settings-ai-completion-uses-other");
    retype(cx, "settings-ai-field-Endpoint", CHAT);
    retype(cx, "settings-ai-field-Completion endpoint", CODE);
    retype(cx, "settings-ai-field-Model", "small");
    let in_effect = |cx: &mut VisualTestContext| {
        let ai = cx.update(|_, cx| ferris_idea_workbench::appearance::ide_settings(cx).ai);
        (ai.endpoint, ai.completion_endpoint, ai.model)
    };
    click(cx, "settings-close");
    click(cx, "settings-close-apply");
    assert_eq!(in_effect(cx), Default::default(), "asks first");
    // No to it: the dialog stays with all that was typed.
    click(cx, KEEP);
    assert_eq!(in_effect(cx), Default::default());
    assert!(shown(cx, "settings-ai-unsaved-Model").is_some());
    click(cx, "settings-close");
    click(cx, "settings-close-apply");
    click(cx, TURN_ON);
    assert_eq!(in_effect(cx).1, "", "the other address asks too");
    click(cx, TURN_ON);
    assert!(bench.read_with(cx, |b, _| b.settings_dialog()).is_none());
    assert_eq!(in_effect(cx), (CHAT.into(), CODE.into(), "small".into()));
    let _ = std::fs::remove_dir_all(&base);
}

/// The address of problem reports asks as well, by clicks and by keys.
#[gpui::test]
fn the_address_of_problem_reports_asks_first(cx: &mut TestAppContext) {
    const GOOD: &str = "https://example.test/new?t={title}&b={body}";
    let (base, bench, cx) = dialog("exposing-report", Page::Advanced, cx);
    let at = ADVANCED
        .iter()
        .position(|a| a.key == "database.report_url")
        .unwrap();
    let row = format!("settings-advanced-row-{at}");
    let saved = |cx: &mut VisualTestContext| ide(&bench, cx).database.report_url;
    let type_address = |cx: &mut VisualTestContext, text: &str| {
        click(cx, &row);
        keys(cx, "cmd-a backspace");
        type_text(cx, text);
        keys(cx, "enter");
    };
    type_address(cx, GOOD);
    assert_eq!(saved(cx), "", "only asks");
    assert_eq!(focused(cx), KEEP);
    click(cx, KEEP);
    assert_eq!(saved(cx), "");
    type_address(cx, GOOD);
    click(cx, TURN_ON);
    assert_eq!(saved(cx), GOOD);
    let said = note(&bench, cx);
    assert!(
        said.starts_with("Exposes: ") && said.ends_with(GOOD),
        "{said}"
    );
    click(cx, "settings-undo");
    assert_eq!(saved(cx), "");
    type_address(cx, GOOD);
    keys(cx, "enter");
    assert_eq!(saved(cx), "", "the keys are on Do Not Use");
    type_address(cx, GOOD);
    keys(cx, "right enter");
    assert_eq!(saved(cx), GOOD);
    // Neither copying only nor the default sends anything to somebody new.
    type_address(cx, "off");
    assert_eq!(saved(cx), "off");
    type_address(cx, "");
    assert_eq!(saved(cx), "");
    let _ = std::fs::remove_dir_all(&base);
}

/// A search hit asks as the page does.
#[gpui::test]
fn a_search_hit_asks_too(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("exposing-hit", Page::Appearance, cx);
    click(cx, "settings-search");
    type_text(cx, "ProxyCommand");
    keys(cx, "enter");
    let at = settings(&bench, cx).read_with(cx, |v, _| (v.page(), v.selected()));
    assert_eq!(at, (Page::VersionControl, 4));
    keys(cx, "space");
    assert_eq!(focused(cx), KEEP);
    assert!(!ide(&bench, cx).ssh.allow_own_proxy_command);
    let _ = std::fs::remove_dir_all(&base);
}

/// MCP over HTTP that did not start says why in its row and is not shown as on; a press switches
/// it off, and the next one asks again (`SPEC-0388` behaviour 50).
#[gpui::test]
fn a_server_that_did_not_start_is_not_shown_as_on(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("exposing-mcp", Page::AgentRights, cx);
    click(cx, "settings-outside-mcp");
    click(cx, TURN_ON);
    let ticked = |cx: &mut VisualTestContext| {
        use ferris_idea_workbench::semantics;
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).unwrap();
            let n = tree
                .iter()
                .find(|n| n.test_id() == Some("settings-outside-mcp"));
            n.unwrap().checked()
        })
    };
    assert_eq!(ticked(cx), Some(true));
    cx.update(|_, cx| cx.set_global(McpHttpProblem(Some("no free port".into()))));
    assert_eq!(ticked(cx), Some(false));
    assert!(shown(cx, "settings-mcp-http-problem").is_some());
    let (said, error) = settings(&bench, cx).read_with(cx, |v, cx| v.status_text(cx));
    assert!(said.contains("no free port") && error, "{said}");
    click(cx, "settings-outside-mcp");
    assert!(!ide(&bench, cx).mcp.http);
    assert!(shown(cx, "settings-mcp-http-problem").is_none());
    click(cx, "settings-outside-mcp");
    assert!(shown(cx, KEEP).is_some());
    let _ = std::fs::remove_dir_all(&base);
}

/// In a small dialog a long description of an inspection scrolls: its severity stays in view and
/// is changed by a click.
#[gpui::test]
fn the_severity_stays_in_view_below_a_long_description(cx: &mut TestAppContext) {
    use ferris_idea_workbench::semantics;
    let (base, _bench, cx) = dialog("inspection-in-view", Page::Inspections, cx);
    cx.simulate_resize(gpui::size(gpui::px(860.), gpui::px(420.)));
    let severity = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).unwrap();
            let n = tree
                .iter()
                .find(|n| n.test_id() == Some("settings-inspection-severity"));
            let n = n.expect("a severity");
            let seen = n.visible_bounds.expect("in view");
            assert!(seen.h >= n.bounds().h - 0.5, "{seen:?} of {:?}", n.bounds());
            let status = tree.iter().find(|n| n.test_id() == Some("settings-status"));
            if let Some(line) = status {
                assert!(seen.y + seen.h <= line.bounds().y, "over the status line");
            }
            n.name().unwrap_or_default().to_owned()
        })
    };
    let before = severity(cx);
    click(cx, "settings-inspection-severity");
    assert_ne!(severity(cx), before);
    let _ = std::fs::remove_dir_all(&base);
}
