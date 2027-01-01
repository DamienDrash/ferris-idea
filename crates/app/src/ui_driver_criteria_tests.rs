//! The criteria of the UI driver (`SPEC-0319` AK-4 to AK-8, AK-10, UISEC-2, UISEC-4, UISEC-5 and
//! UISEC-9) on the real views, in a window of GPUI's test platform. External calls come from a
//! scripted MCP client over the window's own HTTP server; the settings folder and the grants are
//! the tests' own.

use std::collections::HashMap;

use ferris_idea_ui::keymap::EventStrokes;
use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_uidriver::{Input, Level, parse_keys};
use ferris_idea_workbench::semantics::{self, AxAction, Consumer};
use ferris_idea_workbench::settings_model::Page;
use gpui::TestAppContext;
use serde_json::{Value, json};

use crate::ui_driver_window_tests::{
    WINDOWS, agent, call, command, log_lines, project, pump, until, window,
};

const ROW: &str = "role=treeitem[name=\"Cargo.toml\"]";
const RENAME: &str = "role=menuitem[name=\"Rename…\"]";

/// AK-4 at the window level: the secondary click on a tree item opens its context menu, whose items
/// are found by role and name and chosen by a click. (Control-click and the native level need a
/// real window: the self-test's group `mouse`.)
#[gpui::test]
fn ak4_a_context_menu_is_found_by_role_and_name(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = project("ak4", true, &["ui", "write"]);
    let mut w = window(&root, &settings, true, cx);
    let client = agent(&settings);
    let open = json!({"locator": ROW, "action": "context_click"});
    let (client, r) = call(&mut w, client, "ui_act", open.clone());
    r.unwrap();
    let find = json!({"locator": RENAME, "wait": true});
    let (client, r) = call(&mut w, client, "ui_find", find);
    let r = r.unwrap();
    assert_eq!(r["count"], 1, "{r}");
    // The menu holds its items.
    let inside = json!({"locator": "role=menu >> role=menuitem[name=\"Delete…\"]"});
    let (client, r) = call(&mut w, client, "ui_find", inside);
    assert_eq!(r.unwrap()["count"], 1);

    // UISEC-4: Paste reads the clipboard: reserved, whatever is granted, and the menu stays.
    let paste =
        json!({"locator": "role=menuitem[name=\"Paste\"]", "action": "click", "force": true});
    let (client, r) = call(&mut w, client, "ui_act", paste);
    let e = r.unwrap_err();
    assert!(e.starts_with("reserved"), "{e}");
    assert!(w.cx.update(|_, cx| w.bench.read(cx).context_menu_items().is_some()));

    let choose = json!({"locator": RENAME, "action": "click"});
    let (_client, r) = call(&mut w, client, "ui_act", choose);
    r.unwrap();
    let bench = w.bench.clone();
    until(w.cx, "Rename asks for the name", |cx| {
        cx.update(|_, cx| bench.read(cx).name_prompt_state().is_some())
    });
}

/// AK-7: a disabled item answers `not_enabled`; with `force` the click is delivered, and nothing
/// happens. The project's own folder cannot be deleted, so its Delete… is disabled.
#[gpui::test]
fn ak7_a_forced_click_on_a_disabled_item_does_nothing(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = project("ak7", true, &["ui", "write"]);
    let mut w = window(&root, &settings, true, cx);
    let client = agent(&settings);
    let folder = root.file_name().unwrap().to_str().unwrap().to_owned();
    let open =
        json!({"locator": format!("role=treeitem[name=\"{folder}\"]"), "action": "context_click"});
    let (client, r) = call(&mut w, client, "ui_act", open);
    r.unwrap();
    let click = |force: bool| json!({"locator": "role=menuitem[name=\"Delete…\"]", "action": "click", "force": force, "timeout_ms": 500});
    let (client, r) = call(&mut w, client, "ui_act", click(false));
    let e = r.unwrap_err();
    assert!(e.starts_with("not_enabled"), "{e}");
    let (_client, r) = call(&mut w, client, "ui_act", click(true));
    r.expect("the click is delivered");
    for _ in 0..5 {
        pump(w.cx);
    }
    w.cx.update(|_, cx| {
        let b = w.bench.read(cx);
        assert_eq!(b.delete_question(), None);
        assert!(b.context_menu_items().is_some(), "the menu stays open");
    });
    assert!(root.is_dir());
}

const TEXT: &str = "@ö é ß 日本語 🦀";

/// AK-6: the text arrives exactly as written, in the editor and in the Search Everywhere field.
/// Text goes the way of an input method and asks no layout (`ak5_keys_on_a_german_layout`).
#[gpui::test]
fn ak6_text_arrives_exactly(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = project("ak6", true, &["ui", "write"]);
    std::fs::write(root.join("empty.txt"), "").unwrap();
    let mut w = window(&root, &settings, true, cx);
    let client = agent(&settings);
    let open = json!({"command": "open_file", "path": "empty.txt"});
    let (client, r) = command(&mut w, client, open);
    r.unwrap();
    let (client, r) = command(
        &mut w,
        client,
        json!({"command": "type_text", "text": TEXT}),
    );
    r.unwrap();
    pump(w.cx);
    let text = w.cx.update(|_, cx| w.bench.read(cx).active_text(cx));
    assert_eq!(text.as_deref(), Some(TEXT));

    let search = json!({"command": "invoke", "action": "SearchEverywhere"});
    let (client, r) = command(&mut w, client, search);
    r.unwrap();
    let (_client, r) = command(
        &mut w,
        client,
        json!({"command": "type_text", "text": TEXT}),
    );
    r.unwrap();
    pump(w.cx);
    let query = w.cx.update(|_, cx| {
        let popup = w.bench.read(cx).everywhere().expect("the popup is open");
        popup.read(cx).query_text(cx)
    });
    assert_eq!(query, TEXT);
    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    assert!(!log.contains("日本語"), "typed text in the log");
}

/// AK-5, the layouts, without touching the person's input source: the key the driver sends for
/// `cmd-[` is the one a German keyboard has there (Ö), and the keymap reads it as Back, as it reads
/// `cmd-[` on a US one; ⌥F12 opens the terminal on both. No such key carries a character, so none
/// is typed.
#[test]
fn ak5_keys_on_a_german_layout() {
    // As macOS's "German" moves them (gpui_platform_macos, `keyboard.rs`).
    let german: HashMap<char, char> = [('[', 'ö'), ('/', 'ß'), (';', 'ü'), ('\'', '´')].into();
    let us: Option<&HashMap<char, char>> = None;
    let key = |text: &str| parse_keys(text).unwrap().remove(0);
    let actions = |stroke: &gpui::Keystroke, layout: Option<&HashMap<char, char>>| -> Vec<String> {
        let m = &stroke.modifiers;
        let read = EventStrokes::of(&stroke.key, m.control, m.alt, m.shift, m.platform, layout);
        let keymap = ferris_idea_workbench::keymaps::current();
        let read = read.resolve(&keymap).expect("a stroke of the keymap");
        let found = keymap.actions_for(&read, None);
        found.into_iter().map(str::to_owned).collect()
    };
    for (text, on_german, action) in [
        ("cmd-[", "ö", "Back"),
        ("alt-f12", "f12", "ActivateTerminalToolWindow"),
    ] {
        for (layout, expected) in [
            (us, text.rsplit('-').next().unwrap()),
            (Some(&german), on_german),
        ] {
            let stroke = crate::ui_driver::keystroke_on(&key(text), layout);
            assert_eq!(stroke.key, expected, "{text}");
            assert_eq!(stroke.key_char, None, "{text} types nothing");
            let found = actions(&stroke, layout);
            assert!(found.iter().any(|a| a == action), "{text}: {found:?}");
        }
    }
}

/// AK-8 against a window: the shortcut opens the Commit window, the Commit button is found and
/// disabled, and `drive find … --json` prints the same element.
#[gpui::test]
fn ak8_the_commit_button_over_mcp_and_the_command_line(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = project("ak8", true, &["ui"]);
    let git = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .status()
        .unwrap();
    assert!(git.success());
    let mut w = window(&root, &settings, true, cx);
    // The Project window has the keys, as in a window the person has just used.
    let bench = w.bench.clone();
    bench.update_in(w.cx, |b, window, cx| {
        b.toggle_tool_window(ToolWindow::Project, window, cx)
    });
    w.cx.run_until_parked();
    let client = agent(&settings);
    let press = json!({"action": "press", "keys": "cmd-0"});
    let (client, r) = call(&mut w, client, "ui_act", press);
    r.unwrap();
    let button = "role=button[name=\"Commit\"]";
    let find = json!({"locator": button, "wait": true});
    let (client, r) = call(&mut w, client, "ui_find", find);
    let over_mcp = r.unwrap();
    assert_eq!(over_mcp["count"], 1, "{over_mcp}");
    let disabled = json!({"locator": button, "matcher": "disabled"});
    let (client, r) = call(&mut w, client, "ui_expect", disabled);
    r.unwrap();
    let line = [button.to_owned(), "--json".to_owned()];
    let (tool, args) = crate::drive::call_of("find", &line[..1]).ok().unwrap();
    let (_client, r) = call(&mut w, client, tool, args);
    let printed: Value = serde_json::from_str(&crate::drive::as_json(&r.unwrap())).unwrap();
    for key in ["id", "role", "name", "test_id", "bounds"] {
        assert_eq!(
            printed["matches"][0][key], over_mcp["matches"][0][key],
            "{key}"
        );
    }
    assert_eq!(printed["matches"][0]["test_id"], "commit-button");
}

/// AK-10: a semantic request is answered without a screen, by the element that offers it; one it
/// does not offer, or on an element under a menu, changes nothing.
#[gpui::test]
fn ak10_semantic_requests_without_a_screen(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = project("ak10", true, &["ui", "write"]);
    let mut w = window(&root, &settings, true, cx);
    let client = agent(&settings);
    let menu = json!({"locator": ROW, "action": "show_context_menu"});
    let (client, r) = call(&mut w, client, "ui_act", menu);
    r.unwrap();
    let invoke = json!({"locator": RENAME, "action": "invoke"});
    let (_client, r) = call(&mut w, client, "ui_act", invoke);
    r.unwrap();
    let bench = w.bench.clone();
    until(w.cx, "Rename asks for the name", |cx| {
        cx.update(|_, cx| bench.read(cx).name_prompt_state().is_some())
    });
    semantics::set_consumer(Consumer::SelfTest, true);
    w.cx.update(|window, _| window.refresh());
    w.cx.run_until_parked();
    let r = w.cx.update(|window, cx| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let row = tree
            .iter()
            .find(|n| n.test_id() == Some("project-row-Cargo.toml"))
            .unwrap();
        let request = Input::Semantic {
            element: row.id,
            action: "expand".into(),
            value: None,
        };
        crate::ui_driver::deliver(window, cx, &[request], Level::Semantic)
    });
    semantics::set_consumer(Consumer::SelfTest, false);
    assert!(r.unwrap_err().to_string().contains("expand"));
}

/// UISEC-2 in the window: the rows that switch UI automation and the MCP server are reserved, at
/// every level and with `force`; the settings stay.
#[gpui::test]
fn uisec2_the_switches_of_driving_are_reserved(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let rights = ["ui", "write", "run", "settings", "trust"];
    let (root, settings) = project("uisec2", true, &rights);
    let mut w = window(&root, &settings, true, cx);
    let bench = w.bench.clone();
    w.cx.update(|window, cx| {
        bench.update(cx, |b, cx| b.open_settings(Page::AgentRights, window, cx))
    });
    let mut client = agent(&settings);
    for row in ["settings-outside-mcp", "settings-outside-window"] {
        for args in [
            json!({"action": "click", "force": true}),
            json!({"action": "click", "level": "semantic", "force": true}),
            json!({"action": "invoke", "force": true}),
            json!({"action": "press", "keys": "space", "force": true}),
        ] {
            let mut args = args;
            args["locator"] = json!(format!("id={row}"));
            let (c, r) = call(&mut w, client, "ui_act", args.clone());
            client = c;
            let e = r.unwrap_err();
            assert!(e.starts_with("reserved"), "{args}: {e}");
        }
    }
    let ide =
        w.cx.update(|_, cx| ferris_idea_workbench::appearance::ide_settings(cx));
    assert!(ide.mcp.http && ide.ui.driver.external, "nothing changed");
    let refused = log_lines(&root);
    assert!(
        refused
            .iter()
            .filter(|l| l["outcome"] == "reserved")
            .count()
            >= 8
    );
}

/// UISEC-5: in the project window, every tool window but the Terminal (which would start a shell),
/// every Settings page and the menu of a file, what can be acted on declares its effect or is
/// reserved.
#[gpui::test]
fn uisec5_the_real_views_declare_what_they_do(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = project("uisec5", true, &["ui"]);
    // The Remote Host window lists the hosts of a configuration of the test's own.
    ferris_idea_remote::testing::isolate_ssh();
    let ssh = settings.join("ssh_config");
    std::fs::write(&ssh, "").unwrap();
    let w = window(&root, &settings, true, cx);
    w.bench.update(w.cx, |b, _| {
        b.set_remote_ssh(vec!["-F".to_owned(), ssh.display().to_string()])
    });
    semantics::set_consumer(Consumer::SelfTest, true);
    let mut missing = std::collections::BTreeSet::new();
    let mut seen = 0;
    let mut look = |place: &str, cx: &mut gpui::VisualTestContext| {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = cx
            .update(|window, _| semantics::tree(semantics::window_id(window)))
            .unwrap();
        for n in tree.iter() {
            let acts = [AxAction::Click, AxAction::Focus, AxAction::Expand]
                .into_iter()
                .any(|a| n.node.supports_action(a));
            seen += usize::from(acts);
            if acts && n.effects.is_none() && n.reserved.is_none() {
                let name = n.test_id().or(n.name()).unwrap_or("?");
                missing.insert(format!("{place}: {name}"));
            }
        }
    };
    let bench = w.bench.clone();
    look("window", w.cx);
    for tool in ToolWindow::ALL {
        if tool == ToolWindow::Terminal {
            continue;
        }
        for _ in 0..2 {
            w.cx.update(|window, cx| {
                bench.update(cx, |b, cx| b.toggle_tool_window(tool, window, cx))
            });
            look(&format!("{tool:?}"), w.cx);
        }
    }
    for page in Page::ALL {
        w.cx.update(|window, cx| bench.update(cx, |b, cx| b.open_settings(page, window, cx)));
        look(&format!("Settings {page:?}"), w.cx);
        w.cx.simulate_keystrokes("escape");
    }
    semantics::set_consumer(Consumer::SelfTest, false);
    assert!(seen > 100, "{seen} elements to act on");
    let missing: Vec<String> = missing.into_iter().collect();
    assert!(missing.is_empty(), "undeclared:\n{}", missing.join("\n"));
}

/// The TCP ports this process listens on.
fn listening() -> Vec<String> {
    let out = std::process::Command::new("lsof")
        .args(["-nP", "-a", "-iTCP", "-sTCP:LISTEN", "-Fn", "-p"])
        .arg(std::process::id().to_string())
        .output()
        .expect("lsof");
    let mut ports: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.starts_with('n'))
        .map(str::to_owned)
        .collect();
    ports.sort();
    ports.dedup();
    ports
}

/// UISEC-9: driving opens no socket: the process listens on the same ports with the switch off, on
/// and while a client drives.
#[gpui::test]
fn uisec9_driving_opens_no_socket(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = project("uisec9", true, &["ui"]);
    let mut w = window(&root, &settings, false, cx);
    let client = agent(&settings);
    let off = listening();
    assert!(!off.is_empty(), "the window's MCP server listens");
    assert!(
        off.iter()
            .all(|p| p.contains("127.0.0.1") || p.contains("[::1]")),
        "{off:?}"
    );
    w.cx.update(|_, cx| {
        let mut ide = ferris_idea_workbench::appearance::ide_settings(cx);
        ide.ui.driver.external = true;
        ferris_idea_workbench::appearance::set_ide_settings(ide, cx).unwrap();
    });
    assert_eq!(listening(), off, "switched on");
    let (_client, r) = call(&mut w, client, "ui_find", json!({"locator": ROW}));
    r.unwrap();
    assert_eq!(listening(), off, "while a client drives");
}
