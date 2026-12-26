//! Security criteria of the UI driver (`SPEC-0319`) in windows of GPUI's test platform, driven by
//! a scripted MCP client over the window's own HTTP server: two project windows (UISEC-7), Esc
//! pressed by the user while a call waits (UISEC-10), the marking (UISEC-12), what only the person
//! decides about plugins and in the database (UISEC-4) and the secrets of the real views (UISEC-6). The settings folder,
//! the plugins folder and the grants are the tests' own.

use std::path::Path;

use ferris_idea_mcp::client::{Client, running_windows};
use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_uidriver::{Input, Level, Rect};
use ferris_idea_workbench::semantics::{self, Consumer};
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::{WorkbenchView, project_windows};
use gpui::{TestAppContext, VisualTestContext, px};
use serde_json::json;

use crate::ui_driver_window_tests::{WINDOWS, agent, call, log_lines, project, until, window};

/// UISEC-7: a client of project A's route reaches neither the elements of project B's window nor
/// the window by its id; nothing changes there.
#[gpui::test]
fn uisec7_a_client_reaches_only_its_own_projects_window(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root_a, settings) = project("iso-a", true, &["ui"]);
    let (root_b, _) = project("iso-b", true, &["ui"]);
    std::fs::write(root_b.join("only-in-b.txt"), "b\n").unwrap();
    let mut a = window(&root_a, &settings, true, cx);
    let at = root_b.clone();
    let handle = a.cx.cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let b = handle.root(&mut a.cx.cx).unwrap();
    let shown = root_b.clone();
    a.cx.cx
        .update(|cx| project_windows::register_window(&shown, handle.into(), cx));
    let window_b = handle.window_id().as_u64();
    let b_cx = VisualTestContext::from_window(handle.into(), &a.cx.cx).into_mut();
    b_cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    b_cx.run_until_parked();

    let running = running_windows(&settings);
    let connect = |root: &Path| {
        Client::connect_project(&running[0], &root.display().to_string(), "claude-code").unwrap()
    };
    let client = connect(&root_a);
    // The route of A answers for A's window: its own file is there, B's is not.
    let own = json!({"locator": "role=treeitem[name=\"Cargo.toml\"]"});
    let (client, r) = call(&mut a, client, "ui_find", own);
    assert_eq!(r.unwrap()["count"], 1);
    let theirs = json!({"locator": "role=treeitem[name=\"only-in-b.txt\"]"});
    let (client, r) = call(&mut a, client, "ui_find", theirs.clone());
    assert!(
        r.as_ref().map_or(true, |v| v["count"] == 0),
        "B's file through A's route: {r:?}"
    );
    // B's window by its id: not visible to this route.
    for (tool, args) in [
        ("ui_snapshot", json!({"window": window_b})),
        (
            "ui_act",
            json!({"window": window_b, "action": "press", "keys": "cmd-1"}),
        ),
    ] {
        let (_c, r) = call(&mut a, connect(&root_a), tool, args);
        let e = r.unwrap_err();
        assert!(e.starts_with("not_found"), "{tool}: {e}");
    }
    drop(client);
    assert!(
        semantics::marking(window_b).is_none(),
        "B's window is not marked as driven"
    );
    let open = b_cx.update(|_, cx| b.read(cx).active_file());
    assert_eq!(open, None);
    assert!(log_lines(&root_b).is_empty(), "nothing ran in project B");
}

/// UISEC-10 with the key: Esc pressed by the user while a client waits on an assertion of 10 s
/// cancels it, ends the driving, switches the setting off and is logged; the next call answers
/// `unavailable`.
#[gpui::test]
fn uisec10_escape_of_the_user_stops_a_waiting_client(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = project("esc", true, &["ui"]);
    let mut w = window(&root, &settings, true, cx);
    let id = w.cx.update(|window, _| semantics::window_id(window));
    let mut client = agent(&settings);
    let job = std::thread::spawn(move || {
        let r = client.call(
            "ui_expect",
            json!({"locator": "id=never-there", "matcher": "visible", "timeout_ms": 10_000}),
        );
        (client, r)
    });
    until(w.cx, "the client drives the window", |_| {
        semantics::marking(id).is_some()
    });
    assert!(!job.is_finished(), "the call waits");
    w.cx.simulate_keystrokes("escape");
    until(w.cx, "the call ends", |_| job.is_finished());
    let (client, r) = job.join().unwrap();
    let e = r.unwrap_err();
    assert!(e.starts_with("cancelled"), "{e}");
    assert!(semantics::marking(id).is_none(), "the marking is gone");
    let external = w.cx.update(|_, cx| {
        ferris_idea_workbench::appearance::ide_settings(cx)
            .ui
            .driver
            .external
    });
    assert!(!external, "driving is switched off");
    assert!(
        log_lines(&root)
            .iter()
            .any(|l| l["tool"] == "ui_driver_stop" && l["source"] == "escape"),
        "{:?}",
        log_lines(&root)
    );
    let (_client, r) = call(&mut w, client, "ui_snapshot", json!({}));
    assert!(r.unwrap_err().starts_with("unavailable"));
}

/// Test id, name and bounds of every element of the window but the marking's own.
fn places(window: u64) -> Vec<(Option<String>, Option<String>, Rect)> {
    semantics::tree(window)
        .expect("a tree")
        .iter()
        .filter(|n| !n.test_id().is_some_and(|t| t.starts_with("ui-automation")))
        .map(|n| {
            (
                n.test_id().map(str::to_owned),
                n.name().map(str::to_owned),
                n.bounds(),
            )
        })
        .collect()
}

/// UISEC-12: while a client drives, the chip names it and offers Stop, both in the tree; no other
/// element of the window moves or changes its size.
#[gpui::test]
fn uisec12_the_marking_is_in_the_tree_and_moves_nothing(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = project("marking", true, &["ui"]);
    let mut w = window(&root, &settings, true, cx);
    semantics::set_consumer(Consumer::SelfTest, true);
    let id = w.cx.update(|window, _| {
        window.refresh();
        semantics::window_id(window)
    });
    w.cx.run_until_parked();
    let before = places(id);
    assert!(before.len() > 20, "the window's elements: {}", before.len());

    let client = agent(&settings);
    let (client, r) = call(
        &mut w,
        client,
        "ui_find",
        json!({"locator": "id=run-widget"}),
    );
    r.unwrap();
    let (client, r) = call(
        &mut w,
        client,
        "ui_expect",
        json!({"locator": "role=status[name~=\"Automated by claude-code\"]", "matcher": "visible"}),
    );
    r.unwrap();
    let (_client, r) = call(
        &mut w,
        client,
        "ui_find",
        json!({"locator": "role=button[name=\"Stop\"]"}),
    );
    let r = r.unwrap();
    assert!(
        r["matches"]
            .as_array()
            .is_some_and(|m| m.iter().any(|e| e["test_id"] == "ui-automation-stop")),
        "{r}"
    );
    let after = places(id);
    semantics::set_consumer(Consumer::SelfTest, false);
    assert_eq!(before, after, "the marking changes no layout");
}

/// UISEC-12, the target: before a click is delivered its element is framed and its action point
/// marked, both painted over the window where the element is; nothing in the window moves.
#[gpui::test]
fn uisec12_the_target_is_highlighted_and_the_pointer_marked(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = project("target", true, &["ui", "write"]);
    let w = window(&root, &settings, true, cx);
    semantics::set_consumer(Consumer::SelfTest, true);
    let id = w.cx.update(|window, _| {
        window.refresh();
        semantics::window_id(window)
    });
    w.cx.run_until_parked();
    let before = places(id);
    let row = semantics::tree(id)
        .unwrap()
        .iter()
        .find(|n| n.test_id() == Some("project-row-Cargo.toml"))
        .and_then(|n| n.visible_bounds)
        .expect("the file's row");
    let mut client = agent(&settings);
    let job = std::thread::spawn(move || {
        client.call(
            "ui_act",
            json!({"locator": "id=project-row-Cargo.toml", "action": "click"}),
        )
    });
    let mut painted = None;
    until(w.cx, "the click ends", |cx| {
        let shown = |cx: &mut VisualTestContext, name| {
            let b = cx.debug_bounds(name)?;
            Some(Rect::new(
                b.origin.x.into(),
                b.origin.y.into(),
                b.size.width.into(),
                b.size.height.into(),
            ))
        };
        let frame = shown(cx, "ui-automation-highlight");
        let point = shown(cx, "ui-automation-pointer");
        if let (None, Some(f), Some(p)) = (&painted, frame, point) {
            assert!(!job.is_finished(), "marked before the click");
            painted = Some((f, p, places(id)));
        }
        job.is_finished()
    });
    job.join().unwrap().unwrap();
    semantics::set_consumer(Consumer::SelfTest, false);
    let (frame, point, meanwhile) = painted.expect("the target is marked");
    let near = |a: f32, b: f32| (a - b).abs() <= 1.;
    assert!(
        near(frame.x, row.x - 2.)
            && near(frame.y, row.y - 2.)
            && near(frame.w, row.w + 4.)
            && near(frame.h, row.h + 4.),
        "{frame:?} around {row:?}"
    );
    let ((x, y), (px_, py_)) = (row.centre(), point.centre());
    assert!(near(x, px_) && near(y, py_), "{point:?} at {row:?}");
    assert_eq!(before, meanwhile, "the marking changes no layout");
}

/// The file with the commands the person always allows, in the test's plugins folder.
const ALLOWED: &str = "plugin-run-permissions.toml";
const RUNCONFIG: &[u8] = include_bytes!("../../../tests/plugins/runconfig.wasm");

/// UISEC-4, "Always Allow": the question before a plugin's command is the person's. With every
/// right, no click and no key of a client reaches it, and the question itself takes no key of the
/// driver either.
#[gpui::test]
fn uisec4_a_plugins_command_is_allowed_by_the_person_only(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let rights = ["ui", "write", "run", "debug", "settings", "trust"];
    let (root, settings) = project("plugin-run", true, &rights);
    let plugins = settings.join("plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join("runconfig.wasm"), RUNCONFIG).unwrap();
    std::fs::write(
        plugins.join("permissions.json"),
        r#"{"runconfig": ["suggest-commands"]}"#,
    )
    .unwrap();
    let mut w = window(&root, &settings, true, cx);
    let bench = w.bench.clone();
    bench.update_in(w.cx, |b, window, cx| {
        b.set_plugins_dir(plugins.clone());
        b.reload_plugins(cx);
        b.select_run_configuration("Sample Tasks: Say hello", cx);
        b.run_selected(window, cx);
    });
    let open = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|_, cx| bench.read(cx).plugin_run_dialog().is_some())
    };
    assert!(open(w.cx), "the question is open");
    let mut client = agent(&settings);
    for args in [
        json!({"action": "press", "keys": "down down enter"}),
        json!({"action": "press", "keys": "enter"}),
        json!({"action": "click", "locator": "id=plugin-run-choice-2", "force": true}),
        json!({"action": "invoke", "locator": "id=plugin-run-choice-1", "force": true}),
        json!({"action": "click", "locator": "id=run-widget", "force": true}),
    ] {
        let (c, r) = call(&mut w, client, "ui_act", args.clone());
        client = c;
        assert!(open(w.cx), "{args} answered the question");
        let e = r.expect_err(&args.to_string());
        assert!(e.starts_with("reserved"), "{args}: {e}");
    }
    // The question itself, apart from the check before delivery.
    for key in ["down", "down", "enter"] {
        deliver_key(&mut w, key);
    }
    assert!(open(w.cx), "a key of the driver answered the question");
    assert!(!plugins.join(ALLOWED).exists(), "nothing is always allowed");
    let refused = log_lines(&root)
        .iter()
        .filter(|l| l["outcome"] == "reserved")
        .count();
    assert_eq!(refused, 5);
    // The person's own keys decide it: Cancel is still selected.
    w.cx.simulate_keystrokes("enter");
    assert!(!open(w.cx));
    assert!(!plugins.join(ALLOWED).exists());
}

/// Delivers `key` into the window as the driver does, without the engine's checks.
fn deliver_key(w: &mut crate::ui_driver_window_tests::Window, key: &str) {
    let inputs: Vec<Input> = ferris_idea_uidriver::parse_keys(key)
        .unwrap()
        .into_iter()
        .map(Input::Key)
        .collect();
    w.cx.update(|window, cx| {
        crate::ui_driver::deliver(window, cx, &inputs, Level::Window).unwrap()
    });
    w.cx.run_until_parked();
}

/// UISEC-4, plugin installation: Install and the permissions of the plugin under review are the
/// person's: reserved for clients, and the driver's keys neither install nor grant.
#[gpui::test]
fn uisec4_a_plugin_is_installed_by_the_person_only(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let rights = ["ui", "write", "run", "settings", "trust"];
    let (root, settings) = project("plugin-install", true, &rights);
    let plugins = settings.join("plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    let file = root.join("runconfig.wasm");
    std::fs::write(&file, RUNCONFIG).unwrap();
    let mut w = window(&root, &settings, true, cx);
    let bench = w.bench.clone();
    bench.update_in(w.cx, |b, window, cx| {
        b.set_plugins_dir(plugins.clone());
        b.open_settings(Page::Plugins, window, cx);
    });
    w.cx.run_until_parked();
    let view = bench
        .read_with(w.cx, |b, _| b.settings_dialog())
        .expect("Settings is open");
    view.update(w.cx, |v, cx| v.install_plugin(&file, cx));
    let mut client = agent(&settings);
    let ids = ["plugin-review-install", "plugin-review-grant-0"];
    for id in ids {
        for action in ["click", "invoke"] {
            let args = json!({"locator": format!("id={id}"), "action": action, "force": true});
            let (c, r) = call(&mut w, client, "ui_act", args);
            client = c;
            let e = r.unwrap_err();
            assert!(e.starts_with("reserved"), "{id} {action}: {e}");
        }
    }
    let enter = json!({"action": "press", "keys": "enter"});
    let (_client, r) = call(&mut w, client, "ui_act", enter);
    assert!(r.unwrap_err().starts_with("reserved"));
    // Settings refuses every client as a whole; the elements are reserved in themselves, too.
    semantics::set_consumer(Consumer::SelfTest, true);
    w.cx.update(|window, _| window.refresh());
    w.cx.run_until_parked();
    let tree =
        w.cx.update(|window, _| semantics::tree(semantics::window_id(window)))
            .unwrap();
    semantics::set_consumer(Consumer::SelfTest, false);
    for id in ids {
        let node = tree.iter().find(|n| n.test_id() == Some(id)).expect(id);
        assert_eq!(node.reserved, Some(semantics::Reserved::Decision), "{id}");
    }
    for key in ["space", "enter"] {
        deliver_key(&mut w, key);
    }
    view.read_with(w.cx, |v, _| {
        assert!(v.plugin_review().is_some(), "still under review");
        assert!(v.review_grants().is_empty(), "nothing is granted");
    });
    assert!(!plugins.join("runconfig.wasm").exists(), "not installed");
}

const PASSWORD: &str = "hunter2-KNOWN-PASSWORD";
const VARIABLE: &str = "hunter2-KNOWN-VARIABLE";
/// Made up; it only has the form of a token.
const TOKEN: &str = "ghp_FAKEFAKEFAKEFAKEFAKEFAKEFAKE0000";

/// UISEC-6 on the real views: the password typed into the connection dialog, a run configuration's
/// variable and a token on the terminal's screen are in no answer, error, trace, log or screenshot,
/// nor in what the process of the window prints. Runs itself again as a process of its own, whose
/// output it reads. The test platform draws no pixels: the picture is made up, what is filled in it
/// comes from the window's own tree; the renderer's read-back needs a screen.
#[gpui::test]
fn uisec6_no_secret_of_the_real_views_leaves(cx: &mut TestAppContext) {
    const CHILD: &str = "FERRIS_IDEA_TEST_UISEC6";
    if std::env::var_os(CHILD).is_some() {
        return secrets_stay(cx);
    }
    let (_, module) = module_path!().split_once("::").unwrap();
    let name = format!("{module}::uisec6_no_secret_of_the_real_views_leaves");
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([&name, "--exact", "--nocapture"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    let printed = [out.stdout, out.stderr].concat();
    let printed = String::from_utf8_lossy(&printed);
    assert!(
        out.status.success() && printed.contains("1 passed"),
        "{printed}"
    );
    for secret in ["hunter2", TOKEN] {
        assert!(!printed.contains(secret), "printed: {printed}");
    }
}

fn secrets_stay(cx: &mut TestAppContext) {
    ferris_idea_workbench::set_local_shell(Some("/bin/sh".into()), Vec::new());
    let (root, settings) = project("secrets", true, &["ui", "write", "terminal-read"]);
    std::fs::write(
        root.join(".ferris-idea/run.toml"),
        format!(
            "[[run]]\nname = \"job\"\ncommand = [\"true\"]\nenv = {{ API_TOKEN = \"{VARIABLE}\" }}\n"
        ),
    )
    .unwrap();
    let mut w = window(&root, &settings, true, cx);
    let bench = w.bench.clone();
    let mut client = agent(&settings);
    let mut texts = Vec::new();
    let (c, r) = call(&mut w, client, "ui_trace", json!({"command": "start"}));
    client = c;
    r.unwrap();

    bench.update_in(w.cx, |b, window, cx| {
        b.open_connection_dialog(None, window, cx)
    });
    let dialog = w.cx.update(|_, cx| bench.read(cx).connection_dialog());
    let url = format!("postgres://me:{PASSWORD}@localhost/db");
    dialog
        .expect("the connection dialog")
        .update(w.cx, |d, cx| {
            d.set_field("Password", PASSWORD, cx);
            d.set_field("URL", &url, cx);
        });
    client = read_everything(&mut w, client, "conn-password", PASSWORD, &mut texts);
    client = read_everything(&mut w, client, "conn-url-field", &url, &mut texts);
    // Escape of the person would end the client's session (UISEC-10).
    deliver_key(&mut w, "escape");
    assert!(w.cx.update(|_, cx| bench.read(cx).connection_dialog().is_none()));

    bench.update_in(w.cx, |b, window, cx| {
        b.open_run_config_editor(Some("job".into()), window, cx)
    });
    let value = format!("API_TOKEN={VARIABLE}");
    client = read_everything(&mut w, client, "run-config-environment", &value, &mut texts);
    deliver_key(&mut w, "escape");
    assert!(w.cx.update(|_, cx| bench.read(cx).run_config_dialog().is_none()));

    bench.update_in(w.cx, |b, window, cx| {
        b.toggle_tool_window(ToolWindow::Terminal, window, cx)
    });
    w.cx.run_until_parked();
    let terminal =
        w.cx.update(|_, cx| bench.read(cx).terminal())
            .expect("the terminal");
    terminal.update(w.cx, |t, _| t.send_text(&format!("echo {TOKEN}\n")));
    until(w.cx, "the token is on the screen", |cx| {
        cx.update(|_, cx| terminal.read(cx).shown_text().matches(TOKEN).count() >= 2)
    });
    let (c, r) = call(&mut w, client, "ui_snapshot", json!({"format": "text"}));
    texts.push(r.unwrap().to_string());
    let tree = drawn_tree(&mut w);
    let at = tree
        .iter()
        .find(|n| n.test_id() == Some("terminal-view"))
        .and_then(|n| n.visible_bounds)
        .expect("the terminal is in the tree");
    for terminal_read in [false, true] {
        assert_filled(&tree, terminal_read, at);
    }

    let (_c, r) = call(
        &mut w,
        c,
        "ui_trace",
        json!({"command": "stop", "path": "traces"}),
    );
    texts.push(r.unwrap().to_string());
    let mut folders = vec![root.join("traces"), settings.join("ide-settings.toml")];
    folders.push(root.join(".ferris-idea/agent-log.jsonl"));
    let mut files = 0;
    while let Some(at) = folders.pop() {
        if at.is_dir() {
            folders.extend(std::fs::read_dir(at).unwrap().map(|e| e.unwrap().path()));
        } else if let Ok(bytes) = std::fs::read(&at) {
            files += 1;
            texts.push(String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    assert!(files >= 2, "the trace and the log were read");
    for t in &texts {
        // Not printed: the output of this process is read, too.
        assert!(!t.contains("hunter2") && !t.contains(TOKEN), "a secret");
    }
}

/// Reads the secret field `id`, which shows `value`, in every way a client has; adds the answers
/// to `texts` and checks that a screenshot has the field filled.
fn read_everything(
    w: &mut crate::ui_driver_window_tests::Window,
    client: Client,
    id: &'static str,
    value: &str,
    texts: &mut Vec<String>,
) -> Client {
    let mut client = client;
    let locator = format!("id={id}");
    for (tool, args) in [
        ("ui_find", json!({"locator": locator, "wait": true})),
        ("ui_snapshot", json!({})),
        ("ui_snapshot", json!({"format": "text"})),
        (
            "ui_expect",
            json!({"locator": locator, "matcher": "value", "text": value, "timeout_ms": 200}),
        ),
        (
            "ui_act",
            json!({"locator": locator, "action": "type", "text": "x"}),
        ),
    ] {
        let (c, r) = call(w, client, tool, args);
        client = c;
        match (tool, &r) {
            ("ui_find", Ok(v)) => {
                assert_eq!(v["matches"][0]["secret"], true, "{id}");
                assert_eq!(v["matches"][0]["empty"], false, "{id}");
            }
            ("ui_expect", r) => assert!(r.is_err(), "{id}: the value was confirmed"),
            ("ui_act", r) => {
                assert!(r.as_ref().is_err_and(|e| e.starts_with("reserved")), "{id}")
            }
            (_, r) => assert!(r.is_ok(), "{tool} {id}"),
        }
        texts.push(match r {
            Ok(v) => v.to_string(),
            // The text the client asked for itself comes back in no error either.
            Err(e) => e,
        });
    }
    let tree = drawn_tree(w);
    // Where the field was painted, not where the tree says it is.
    let b = w.cx.debug_bounds(id).expect(id);
    let at = Rect::new(
        b.origin.x.into(),
        b.origin.y.into(),
        b.size.width.into(),
        b.size.height.into(),
    );
    assert_filled(&tree, false, at);
    client
}

fn drawn_tree(w: &mut crate::ui_driver_window_tests::Window) -> std::rc::Rc<semantics::Tree> {
    semantics::set_consumer(Consumer::SelfTest, true);
    w.cx.update(|window, _| window.refresh());
    w.cx.run_until_parked();
    let tree =
        w.cx.update(|window, _| semantics::tree(semantics::window_id(window)));
    semantics::set_consumer(Consumer::SelfTest, false);
    tree.expect("a tree")
}

/// The PNG a client gets of a window of this `tree`, decoded: every pixel at `at` is the fill, and
/// the rest of the picture is not.
fn assert_filled(tree: &semantics::Tree, terminal_read: bool, at: Rect) {
    use base64::Engine as _;
    let (width, height, scale) = (1372 * 2, 860 * 2, 2.);
    let ink = [1u8, 2, 3, 255];
    let shot = crate::ui_driver::Shot {
        pixels: ink.repeat((width * height) as usize),
        width,
        height,
        scale,
        masks: ferris_idea_uidriver::shot::masked_bounds(tree, terminal_read),
        cut: None,
        capture: std::time::Duration::ZERO,
    };
    let answer = shot.finish().unwrap();
    let png = base64::engine::general_purpose::STANDARD
        .decode(answer["png_base64"].as_str().unwrap())
        .unwrap();
    let picture = image::load_from_memory(&png).unwrap().to_rgba8();
    assert!(at.w > 20. && at.h > 10., "{at:?}");
    let (left, top) = ((at.x * scale).ceil() as u32, (at.y * scale).ceil() as u32);
    let right = (((at.x + at.w) * scale) as u32).min(width);
    let bottom = (((at.y + at.h) * scale) as u32).min(height);
    for y in top..bottom {
        for x in left..right {
            let p = picture.get_pixel(x, y).0;
            assert_eq!(
                p,
                ferris_idea_uidriver::shot::MASK_RGBA,
                "{x},{y} of {at:?}"
            );
        }
    }
    assert_eq!(
        picture.get_pixel(0, 0).0,
        ink,
        "only the secrets are filled"
    );
}

/// A window on a project whose SQLite database `shop.db` has the table `item` with one row; the
/// table is selected in the Database window, which has the keyboard. `None` without `sqlite3`.
#[cfg(target_os = "macos")]
fn with_a_table(
    tag: &str,
    cx: &mut TestAppContext,
) -> Option<(
    crate::ui_driver_window_tests::Window,
    std::path::PathBuf,
    std::path::PathBuf,
)> {
    let (root, settings) = project(tag, true, &["ui", "write"]);
    let db = root.join("shop.db");
    if !std::process::Command::new("sqlite3")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("skipped: no sqlite3");
        return None;
    }
    sqlite(
        &db,
        "create table item(id integer primary key); insert into item values (1)",
    );
    std::fs::write(
        root.join(".ferris-idea/connections.toml"),
        format!(
            "[[connection]]\nid = \"shop\"\nname = \"shop\"\ndialect = \"sqlite\"\npath = \"{}\"\n",
            db.display()
        ),
    )
    .unwrap();
    let w = window(&root, &settings, true, cx);
    w.bench
        .update_in(w.cx, |b, window, cx| b.toggle_database(window, cx));
    w.cx.run_until_parked();
    let view = w.bench.read_with(w.cx, |b, _| b.database_view()).unwrap();
    view.update(w.cx, |v, cx| assert!(v.select_label("shop", cx)));
    w.cx.update(|window, cx| window.focus(&view.read(cx).focus(), cx));
    w.cx.simulate_keystrokes("right");
    until(w.cx, "the tables are read", |cx| {
        view.update(cx, |v, cx| {
            v.expand_all_tables(cx);
            v.visible().iter().any(|(_, n, _)| n == "item")
        })
    });
    view.update(w.cx, |v, cx| assert!(v.select_label("item", cx)));
    w.cx.update(|window, cx| window.focus(&view.read(cx).focus(), cx));
    w.cx.run_until_parked();
    Some((w, settings, db))
}

#[cfg(target_os = "macos")]
fn sqlite(db: &Path, sql: &str) -> String {
    let out = std::process::Command::new("sqlite3")
        .arg(db)
        .arg(sql)
        .output()
        .expect("sqlite3 runs");
    assert!(out.status.success(), "{sql}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

#[cfg(target_os = "macos")]
fn tables(db: &Path) -> String {
    sqlite(
        db,
        "select name from sqlite_master where type = 'table' order by name",
    )
}

/// UISEC-4, UISEC-21: with the statement of Copy Table prepared, Enter of a client that may write
/// starts nothing; the person's Enter does.
#[cfg(target_os = "macos")]
#[gpui::test]
fn uisec4_a_table_is_copied_by_the_person_only(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let Some((mut w, settings, db)) = with_a_table("db-copy", cx) else {
        return;
    };
    w.cx.simulate_keystrokes("f5");
    w.cx.run_until_parked();
    let bench = w.bench.clone();
    let dialog = bench
        .read_with(w.cx, |b, _| b.copy_table_dialog())
        .expect("the dialog is open");
    until(w.cx, "the statement is prepared", |cx| {
        dialog.read_with(cx, |d, cx| d.preview(cx).is_ok())
    });
    let copy = dialog.read_with(w.cx, |d, cx| d.target(cx)).table;

    let client = agent(&settings);
    let enter = json!({"action": "press", "keys": "enter"});
    let (_client, r) = call(&mut w, client, "ui_act", enter);
    let untouched = bench.read_with(w.cx, |b, _| b.copy_table_dialog().is_some())
        && dialog.read_with(w.cx, |d, _| d.note().is_none());
    assert!(untouched, "a client's Enter started the copy: {r:?}");
    let e = r.expect_err("a client's Enter");
    assert!(e.starts_with("reserved"), "{e}");
    assert_eq!(tables(&db), "item");

    w.cx.simulate_keystrokes("enter");
    until(w.cx, "the person's Enter copies", |cx| {
        bench.read_with(cx, |b, _| b.copy_table_dialog().is_none())
    });
    assert_eq!(
        sqlite(&db, &format!("select count(*) from \"{copy}\"")),
        "1"
    );
}

/// UISEC-4, UISEC-21: the same for Rename of the Database window.
#[cfg(target_os = "macos")]
#[gpui::test]
fn uisec4_a_table_is_renamed_by_the_person_only(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let Some((mut w, settings, db)) = with_a_table("db-rename", cx) else {
        return;
    };
    w.cx.simulate_keystrokes("shift-f6");
    let bench = w.bench.clone();
    until(w.cx, "the dialog is open", |cx| {
        bench.read_with(cx, |b, _| b.db_rename_dialog().is_some())
    });
    let dialog = bench.read_with(w.cx, |b, _| b.db_rename_dialog()).unwrap();
    w.cx.simulate_keystrokes("cmd-a");
    w.cx.simulate_input("article");
    until(w.cx, "the statement is prepared", |cx| {
        dialog.read_with(cx, |d, cx| {
            d.new_name(cx) == "article" && d.preview().is_ok()
        })
    });

    let client = agent(&settings);
    let enter = json!({"action": "press", "keys": "enter"});
    let (_client, r) = call(&mut w, client, "ui_act", enter);
    let untouched = bench.read_with(w.cx, |b, _| b.db_rename_dialog().is_some())
        && dialog.read_with(w.cx, |d, _| d.note().is_none());
    assert!(untouched, "a client's Enter started the rename: {r:?}");
    let e = r.expect_err("a client's Enter");
    assert!(e.starts_with("reserved"), "{e}");
    assert_eq!(tables(&db), "item");

    w.cx.simulate_keystrokes("enter");
    until(w.cx, "the person's Enter renames", |cx| {
        bench.read_with(cx, |b, _| b.db_rename_dialog().is_none())
    });
    assert_eq!(tables(&db), "article");
}
