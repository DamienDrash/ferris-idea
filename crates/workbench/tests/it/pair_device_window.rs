//! `SPEC-0376` in a window of the test harness, by clicks on the controls found through the
//! semantic tree: Tools › Remote Access › Pair a Device… on an in-process local project starts
//! the listener on loopback, a device enters the code, both sides see the same digits, *They
//! match* and the ticked rights pair it, the device works on the project, and Turn Remote Access
//! Off ends its session. `ui` is its own unticked right in the dialog and the device list; *They
//! don't match* stores nothing; closing the window ends a device's session with `window-closed`.
//! A device reads the unsaved text of an open file, is refused every change with `view` only, and
//! with `edit` and `run` its edit appears in the editor and its run and terminal in its log.
//! A QR pairing shows a symbol whose node names no link; a project the window does not serve
//! itself says why.
//!
//! The device list is the process's settings folder (`FERRIS_IDEA_CONFIG_DIR`), never the user's:
//! the test runs itself again as a child process with it set (the crate forbids `unsafe`).

#![cfg(target_os = "macos")]

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ferris_idea_core::notifications::{Kind, Notification};
use ferris_idea_pairing::{
    Identity, PendingPairing, Side, Store, connect_known, fingerprint, start_pairing,
};
use ferris_idea_session::{ClientSession, ErrorCode, Op};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::menu_bar::IdeAction;
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView, hit_targets, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use serde_json::{Value, json};

pub(super) const CHILD: &str = "FERRIS_IDEA_TEST_PAIR_WINDOW";

#[test]
fn a_device_pairs_from_the_window_and_works_on_its_project() {
    in_a_child("pair_device_window::pair_window_child");
}

/// Runs the test `child` in a process of its own with a settings folder of its own.
pub(super) fn in_a_child(child: &str) {
    let name = child.replace("::", "-");
    let base = std::env::temp_dir().join(format!("ferris-idea-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = private(&base).canonicalize().unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", child, "--nocapture", "--test-threads=1"])
        .env(CHILD, &root)
        .env("FERRIS_IDEA_CONFIG_DIR", root.join("config"))
        .env("FERRIS_IDEA_KEY_FILE", "1")
        .output()
        .unwrap();
    let said = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    crate::a_language_of_the_run::pass_on(&said);
    let _ = std::fs::remove_dir_all(&root);
    assert!(out.status.success(), "{said}");
    assert!(
        said.contains("1 passed"),
        "the child ran the window part: {said}"
    );
}

pub(super) fn private(path: &Path) -> PathBuf {
    std::fs::create_dir_all(path).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
    path.to_path_buf()
}

pub(super) fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(120));
    }
    panic!("timed out: {what}");
}

/// The node with test id `id`: its centre and its name.
pub(super) fn node(
    id: &str,
    cx: &mut VisualTestContext,
) -> Option<(gpui::Point<gpui::Pixels>, String)> {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let n = tree.iter().find(|n| n.test_id() == Some(id))?;
        let r = n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.)?;
        Some((
            point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)),
            n.name().unwrap_or_default().to_owned(),
        ))
    })
}

/// Whether the checkbox with test id `id` is ticked, as the semantic tree says.
pub(super) fn checked(id: &str, cx: &mut VisualTestContext) -> Option<bool> {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        tree.iter().find(|n| n.test_id() == Some(id))?.checked()
    })
}

/// Starts pairing in the open dialog and lets a device in `dir` enter the code; returns once
/// both sides show the same digits: the listener's address, the device's store and identity, and
/// its pairing waiting for the window's answer.
fn device_enters_code(
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    name: &'static str,
    vcx: &mut VisualTestContext,
) -> (SocketAddr, Store, Identity, PendingPairing) {
    click("pair-start", vcx);
    device_reads_code(bench, dir, name, vcx)
}

/// The same once pairing has started.
pub(super) fn device_reads_code(
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    name: &'static str,
    vcx: &mut VisualTestContext,
) -> (SocketAddr, Store, Identity, PendingPairing) {
    until(vcx, "the code is shown", |cx| {
        node("pair-code", cx).is_some()
    });
    let (_, code) = node("pair-code", vcx).unwrap();
    let addr = bench.read_with(vcx, |b, _| b.remote_access_state().unwrap().addr);
    let device = Store::open_file(Side::Window, &private(dir).join("remote")).unwrap();
    let id = device.identity().unwrap();
    let pairing = {
        let id = id.clone();
        std::thread::spawn(move || start_pairing(&addr.to_string(), &code, &id, name))
    };
    until(vcx, "the digits are asked", |cx| {
        node("pair-digits", cx).is_some()
    });
    let pending = pairing.join().unwrap().unwrap();
    let (_, digits) = node("pair-digits", vcx).unwrap();
    assert_eq!(digits, pending.digits(), "both sides show the same digits");
    (addr, device, id, pending)
}

/// A copy of the window's listening socket, as a program started at the wrong moment would have it.
fn copy_of_listener(addr: SocketAddr) -> TcpListener {
    (3..1024)
        .filter_map(|fd| std::fs::File::open(format!("/dev/fd/{fd}")).ok())
        .map(|f| TcpStream::from(OwnedFd::from(f)))
        // An accepted connection has the address, too, but also a peer.
        .find(|s| s.local_addr().is_ok_and(|a| a == addr) && s.peer_addr().is_err())
        .map(|s| TcpListener::from(OwnedFd::from(s)))
        .expect("the listener's socket")
}

pub(super) fn click(id: &str, cx: &mut VisualTestContext) {
    let (at, _) = node(id, cx).unwrap_or_else(|| panic!("no control {id} in view"));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// Clicks the toolbar button `name`, found where the window drew it.
fn press(name: &str, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let r = hit_targets::get(name).unwrap_or_else(|| panic!("no button {name} in view"));
    let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

pub(super) fn menu(id: &str, cx: &mut VisualTestContext) {
    cx.dispatch_action(IdeAction { id: id.into() });
    cx.run_until_parked();
}

fn window_of(root: &Path, cx: &mut TestAppContext) -> Entity<WorkbenchView> {
    let shown = root.display().to_string();
    cx.update(|cx| {
        ferris_idea_workbench::project_windows::workbenches(cx)
            .into_iter()
            .find(|b| {
                let b = b.read(cx);
                b.project_root() == root || b.remote_project().is_some_and(|(_, f)| f == shown)
            })
            .expect("a window of the project")
    })
}

pub(super) fn visual(
    bench: &Entity<WorkbenchView>,
    cx: &mut TestAppContext,
) -> &'static mut VisualTestContext {
    let handle = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find(|h| {
                h.downcast::<WorkbenchView>()
                    .and_then(|w| w.root(cx).ok())
                    .is_some_and(|r| &r == bench)
            })
            .expect("the window")
    });
    let vcx = VisualTestContext::from_window(handle, cx).into_mut();
    vcx.simulate_resize(gpui::size(px(1372.), px(900.)));
    vcx
}

pub(super) fn open(dir: &Path, in_process: bool, cx: &mut TestAppContext) -> Entity<WorkbenchView> {
    let s = ferris_idea_core::IdeSettings::default();
    let settings = private(&dir.join("settings"));
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(s));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("a.txt"), "hello\n").unwrap();
    std::fs::write(project.join("b.txt"), "saved\n").unwrap();
    std::fs::create_dir_all(project.join(".ferris-idea")).unwrap();
    std::fs::write(
        project.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"greet\"\ncommand = [\"sh\", \"-c\", \"echo ran-$((40+2))\"]\n\
         [[run]]\nname = \"hold\"\ncommand = [\"sh\", \"-c\", \"echo pid-$$; exec sleep 60\"]\n",
    )
    .unwrap();
    // A local folder opens in-process; the plain window is the one without a backend
    // (`SPEC-0317` v17 detail 16).
    assert!(
        cx.update(|cx| if in_process {
            ferris_idea_workbench::project_windows::open_project(&project, cx)
        } else {
            ferris_idea_workbench::project_windows::open_local_window(&project, None, cx)
        })
        .unwrap()
    );
    window_of(&project, cx)
}

/// The lines of the device's log as the open device list shows them, newest or oldest first.
fn log_lines(cx: &mut VisualTestContext) -> Vec<String> {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        tree.iter()
            .filter(|n| {
                n.test_id()
                    .is_some_and(|id| id.starts_with("device-log-line-"))
            })
            .map(|n| n.name().unwrap_or_default().to_owned())
            .collect()
    })
}

/// The Run window's tabs and whether each still runs.
fn run_tabs(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    bench.read_with(cx, |b, cx| {
        let states = b.run_view().map(|v| v.read(cx).tab_states());
        let states = states.unwrap_or_default().into_iter();
        states.map(|(name, on, ..)| (name, on)).collect()
    })
}

fn labels(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Vec<String> {
    bench.read_with(cx, |b, cx| b.terminal_tab_labels(cx))
}

/// Whether the process whose `pid-<n>` stands in `text` is gone.
fn process_gone(text: &str) -> bool {
    let rest = text.rsplit("pid-").next().unwrap();
    let pid: String = rest.chars().take_while(char::is_ascii_digit).collect();
    assert!(!pid.is_empty(), "{text}");
    let ps = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid])
        .output()
        .unwrap();
    let state = String::from_utf8_lossy(&ps.stdout).trim().to_owned();
    state.is_empty() || state.starts_with('Z')
}

/// The device starts the run `hold`; returns its output once the tab `tab` shows it.
fn device_holds(
    bench: &Entity<WorkbenchView>,
    s: &mut ClientSession,
    tab: &str,
    vcx: &mut VisualTestContext,
) -> String {
    s.call("run.start", json!({ "name": "hold" })).unwrap();
    let mut out = String::new();
    until(vcx, "the window shows the device's run", |cx| {
        out = bench
            .read_with(cx, |b, cx| {
                let view = b.run_view()?.read(cx);
                view.output_of(tab)
            })
            .unwrap_or_default();
        out.contains("pid-")
    });
    assert!(run_tabs(bench, vcx).contains(&(tab.to_owned(), true)));
    out
}

/// SPEC-0376 AK-12: Stop in the Run window and closing the terminal's tab end the device's
/// processes, and the device hears that it was the computer. The keyboard stays in the editor.
fn the_person_ends_what_the_device_started(
    bench: &Entity<WorkbenchView>,
    s: &mut ClientSession,
    vcx: &mut VisualTestContext,
) {
    let events = s.listen_host("");
    // Ends of what it started before may still arrive: `is` names the one meant.
    let told = |s: &mut ClientSession, vcx: &mut VisualTestContext, is: &[(&str, Value)]| {
        let mut found = None;
        until(vcx, "the device is told", |_| {
            s.pump(Duration::from_millis(20));
            found = events
                .try_iter()
                .find(|(_, p)| is.iter().all(|(k, v)| &p[*k] == v));
            found.is_some()
        });
        found.unwrap()
    };
    menu("ActivateRunToolWindow", vcx);
    bench.update_in(vcx, |b, window, cx| b.focus_editor(window, cx));
    let out = device_holds(bench, s, "hold (tablet)", vcx);
    assert!(
        vcx.update(|window, cx| bench
            .read(cx)
            .active_editor_entity()
            .is_some_and(|e| { e.read(cx).focus().is_focused(window) })),
        "the keyboard focus stayed in the editor"
    );
    vcx.update(|_, cx| {
        let view = bench.read(cx).run_view().unwrap();
        view.update(cx, |v, cx| {
            assert_eq!(v.selected_title().as_deref(), Some("hold (tablet)"));
            // A device's run has no configuration to run again here.
            assert!(v.rerun_selected(cx));
        });
    });
    vcx.run_until_parked();
    assert_eq!(run_tabs(bench, vcx).len(), 2, "nothing else was started");
    press("run-stop", vcx);
    let run = [("kind", json!("finished")), ("name", json!("hold"))];
    let (_, end) = told(s, vcx, &run);
    assert_eq!(
        (&end["stopped"], &end["stopped_by"]),
        (&json!(true), &json!("computer"))
    );
    until(vcx, "the process is gone", |_| process_gone(&out));
    until(vcx, "the tab says it ended", |cx| {
        run_tabs(bench, cx).contains(&("hold (tablet)".to_owned(), false))
    });

    // The next terminal takes the ended tab; closing it ends the shell.
    let term = s.call("term.open", json!({})).unwrap();
    until(vcx, "the ended tab is taken", |cx| {
        labels(bench, cx) == ["Terminal (tablet)"]
    });
    let (conn, stream) = (
        s.connection().unwrap(),
        term["stream"].as_u64().unwrap() as u32,
    );
    conn.open_sending(stream);
    conn.send_data(stream, b"echo pid-$$ now\n", Duration::from_secs(5))
        .unwrap();
    let mut said = String::new();
    until(vcx, "the shell's process id", |_| {
        let (bytes, _) = conn.read_stream(stream, Duration::from_millis(50));
        said.push_str(&String::from_utf8_lossy(&bytes));
        // The typed line may be shown twice, before and after the prompt; the answer has a number.
        said.rsplit_once("pid-").is_some_and(|(_, last)| {
            last.starts_with(|c: char| c.is_ascii_digit()) && last.contains(" now\r\n")
        })
    });
    bench.update_in(vcx, |b, window, cx| b.close_terminal_tab(0, window, cx));
    let (_, end) = told(s, vcx, &[("term", term["term"].clone())]);
    assert_eq!(end["closed_by"], "computer");
    until(vcx, "the shell is gone", |_| process_gone(&said));
}

/// SPEC-0376 AK-12: the run of a device that is revoked ends with it. The device calls itself
/// something that looks like markup and turns the text around; the tab shows it as text.
fn a_revoked_devices_run_ends(
    bench: &Entity<WorkbenchView>,
    root: &Path,
    vcx: &mut VisualTestContext,
) {
    menu("Remote.PairDevice", vcx);
    let name = "<b>pad</b>\u{202e}";
    let (addr, store, id, pending) = device_enters_code(bench, &root.join("pad"), name, vcx);
    let stored = std::thread::spawn(move || pending.confirm(&store).map(|_| store));
    click("pair-match", vcx);
    until(vcx, "the rights are asked", |cx| {
        node("pair-right-run", cx).is_some()
    });
    click("pair-right-run", vcx);
    click("pair-confirm", vcx);
    let store = stored.join().unwrap().unwrap();
    click("pair-close", vcx);
    let t = connect_known(&addr.to_string(), &store, &id, name).unwrap();
    let project = root.join("inproc/project");
    let mut s = ClientSession::open(t, project.to_str().unwrap(), "test", "paired", None).unwrap();
    let out = device_holds(bench, &mut s, "hold (<b>pad</b>)", vcx);
    assert_eq!(
        node("device-run-tab-0", vcx).expect("a tab").1,
        "hold (<b>pad</b>)"
    );
    let fp = fingerprint(&id.public);
    click("remote-access-status", vcx);
    click(&format!("device-revoke-{fp}"), vcx);
    click(&format!("device-revoke-{fp}"), vcx);
    until(vcx, "the run of the revoked device is over", |cx| {
        run_tabs(bench, cx) == [("hold (<b>pad</b>)".to_owned(), false)]
    });
    until(vcx, "its process is gone", |_| process_gone(&out));
    click("devices-close", vcx);
    let view = bench.read_with(vcx, |b, _| b.run_view().unwrap());
    view.update(vcx, |v, cx| v.close_selected_tab(cx));
    menu("Remote.AccessOff", vcx);
}

/// SPEC-0376 behaviour 9 with the device `fp`, which holds `view` only: it reads the text the
/// window has not saved and may change and start nothing; with `edit` and `run` ticked in the
/// device list its edit is in the window's editor, its save saves the one buffer, and its run and
/// its terminal work on the project and stand in the log the window shows.
fn device_works_on_the_open_window(
    bench: &Entity<WorkbenchView>,
    project: &Path,
    fp: &str,
    s: &mut ClientSession,
    vcx: &mut VisualTestContext,
) {
    const LIMIT: Duration = Duration::from_secs(20);
    let file = project.join("b.txt");
    let on_disk = || std::fs::read_to_string(&file).unwrap();
    let shown = |cx: &mut VisualTestContext| bench.read_with(cx, |b, cx| b.active_text(cx));
    bench.update_in(vcx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
    });
    until(vcx, "the file is open", |cx| {
        shown(cx).as_deref() == Some("saved\n")
    });
    vcx.simulate_input("unsaved ");
    assert_eq!(shown(vcx).as_deref(), Some("unsaved saved\n"));
    // The window sends its edits to the document store on its own beat.
    until(vcx, "the device reads the unsaved text", |_| {
        s.pump(Duration::from_millis(20));
        if s.doc("b.txt").is_none() {
            s.open_doc("b.txt").unwrap();
        }
        s.doc("b.txt").unwrap().text() == "unsaved saved\n"
    });
    assert_eq!(on_disk(), "saved\n", "nothing was saved for it");

    // `view` changes nothing and starts nothing.
    for (method, params) in [
        ("doc.edit", json!({ "doc": "b.txt" })),
        ("doc.save", json!({ "doc": "b.txt" })),
        ("run.start", json!({ "name": "greet" })),
        ("term.open", json!({})),
    ] {
        let refused = s.call(method, params).expect_err(method);
        assert_eq!(refused.code, ErrorCode::NotGranted, "{method}: {refused:?}");
    }
    assert_eq!(shown(vcx).as_deref(), Some("unsaved saved\n"));

    // The person ticks `edit` and `run`; the open session goes on with them (SPEC-0324 behaviour
    // 8), as soon as the listener has seen the changed device list.
    click("remote-access-status", vcx);
    click(&format!("device-rights-{fp}"), vcx);
    click(&format!("device-right-{fp}-edit"), vcx);
    click(&format!("device-right-{fp}-run"), vcx);
    assert_eq!(checked(&format!("device-right-{fp}-run"), vcx), Some(true));
    click("devices-close", vcx);
    until(vcx, "the open session has the new rights", |_| {
        s.call("device.whoami", json!({})).unwrap()["rights"] == json!(["view", "edit", "run"])
    });

    s.edit(
        "b.txt",
        &[Op {
            at: "unsaved saved\n".len(),
            delete: 0,
            insert: "from the device\n".into(),
        }],
    )
    .unwrap();
    assert!(s.settle(LIMIT), "the edit is taken");
    let both = "unsaved saved\nfrom the device\n";
    until(vcx, "the device's edit is in the window's editor", |cx| {
        shown(cx).as_deref() == Some(both)
    });
    assert_eq!(on_disk(), "saved\n", "still unsaved");
    s.save("b.txt", false).unwrap();
    assert_eq!(on_disk(), both, "one buffer, saved by the device");

    let run = s.call("run.start", json!({ "name": "greet" })).unwrap();
    let conn = s.connection().unwrap();
    let out = conn
        .stream(run["stdout"].as_u64().unwrap() as u32, LIMIT)
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out), "ran-42\n");
    // It is in the Run tool window too, named with the device (behaviour 9b).
    until(vcx, "the ended run is in the Run window", |cx| {
        run_tabs(bench, cx) == [("greet (tablet)".to_owned(), false)]
    });
    let shown = |tab: &str, cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, cx| b.run_view().unwrap().read(cx).output_of(tab))
    };
    assert!(shown("greet (tablet)", vcx).unwrap().contains("ran-42"));

    let term = s.call("term.open", json!({})).unwrap();
    let stream = term["stream"].as_u64().unwrap() as u32;
    conn.open_sending(stream);
    conn.send_data(stream, b"echo term-$((40+2)) $(cat a.txt)\n", LIMIT)
        .unwrap();
    let (mut said, end) = (String::new(), Instant::now() + LIMIT);
    while !said.contains("term-42 hello") && Instant::now() < end {
        let (bytes, _) = conn.read_stream(stream, Duration::from_millis(200));
        said.push_str(&String::from_utf8_lossy(&bytes));
    }
    assert!(said.contains("term-42 hello"), "{said}");
    // The Run window stays where it is; the person opens the Terminal window.
    until(vcx, "the terminal has a tab", |cx| {
        labels(bench, cx).len() == 1
    });
    assert!(bench.read_with(vcx, |b, _| b.run_view().is_some()));
    menu("ActivateTerminalToolWindow", vcx);
    until(vcx, "the window shows the device's terminal", |cx| {
        bench.read_with(cx, |b, cx| {
            b.terminal()
                .is_some_and(|t| t.read(cx).text().contains("term-42 hello"))
        })
    });
    assert_eq!(
        node("device-terminal-tab-0", vcx).expect("a tab").1,
        "Terminal (tablet)"
    );
    // The chat and agents do not get it, also when the person asks to share the tab.
    bench.update_in(vcx, |b, window, cx| b.ai_share_terminal(window, cx));
    assert_eq!(
        bench.read_with(vcx, |b, cx| b.shared_terminal_tabs(cx)),
        Vec::<String>::new()
    );
    let told = ferris_idea_terminal::TerminalRegistry::global()
        .tabs(&bench.read_with(vcx, |b, _| b.project_root().to_path_buf()));
    assert!(told.is_empty(), "no reader of the terminals finds it");
    s.call("term.close", json!({ "term": term["term"] }))
        .unwrap();
    until(vcx, "the tab says that it ended and stays", |cx| {
        labels(bench, cx) == ["Terminal (tablet) (ended)"]
    });
    the_person_ends_what_the_device_started(bench, s, vcx);

    // The person sees in the window what the device started and what it was refused.
    click("remote-access-status", vcx);
    click(&format!("device-log-{fp}"), vcx);
    let log = log_lines(vcx);
    for method in ["run.start", "term.open"] {
        let of = |refused: bool| {
            log.iter()
                .filter(|l| l.starts_with(method) && l.contains("not_granted") == refused)
                .count()
        };
        // Refused once with `view` only; then its own, and the one the person ended.
        assert_eq!((of(true), of(false)), (1, 2), "{method}: {log:?}");
    }
    click("devices-close", vcx);
}

/// The window part; does nothing outside the child of the test above.
#[gpui::test]
fn pair_window_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    crate::a_language_of_the_run::speak();
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    hit_targets::enable();
    // Runs and terminals of the window's backend, bound as the application does at its start.
    ferris_idea_remote::local::set_host_functions(std::sync::Arc::new(|backend| {
        ferris_idea_host::bind(
            backend,
            ferris_idea_host::HostOptions {
                language_servers: false,
                shell: Some("/bin/sh".into()),
                ..ferris_idea_host::HostOptions::default()
            },
        );
    }));

    // A plain local window says why it pairs nothing (AK-6).
    let plain = open(&private(&root.join("plain")), false, cx);
    let vcx = visual(&plain, cx);
    menu("Remote.PairDevice", vcx);
    assert!(
        plain.read_with(vcx, |b, _| b.pair_dialog_model().is_some()),
        "the menu opens the dialog"
    );
    assert!(node("pair-result", vcx).is_some(), "the dialog explains");
    let said = plain.read_with(vcx, |b, _| match &b.pair_dialog_model().unwrap().step {
        ferris_idea_workbench::pair_device_model::Step::Ended(s) => s.clone(),
        other => format!("{other:?}"),
    });
    // v1.4: the reason names no setting; the one v1 named is gone (SPEC-0317 v19).
    assert!(
        said.starts_with("This window has no project of this computer")
            && said.contains("File › Open")
            && !said.contains("Settings"),
        "{said}"
    );
    assert!(node("pair-start", vcx).is_none(), "nothing can start");
    click("pair-close", vcx);

    // The in-process window pairs a device by the code (AK-3).
    let dir = private(&root.join("inproc"));
    let bench = open(&dir, true, cx);
    let project = dir.join("project");
    let vcx = visual(&bench, cx);
    menu("Remote.PairDevice", vcx);
    assert!(node("pair-dialog", vcx).is_some());
    assert!(
        bench.read_with(vcx, |b, _| b.remote_access_state().is_none()),
        "nothing listens yet"
    );
    click("pair-network", vcx);
    assert!(
        node("pair-network-warning", vcx).is_some(),
        "warned before anything listens"
    );
    click("pair-network", vcx);
    click("pair-start", vcx);
    until(vcx, "the code is shown", |cx| {
        node("pair-code", cx).is_some()
    });
    let (_, code) = node("pair-code", vcx).unwrap();
    let addr = bench.read_with(vcx, |b, _| b.remote_access_state().unwrap().addr);
    assert!(addr.ip().is_loopback(), "{addr}");

    let device_dir = private(&root.join("device"));
    let device = Store::open_file(Side::Window, &device_dir.join("remote")).unwrap();
    let id = device.identity().unwrap();
    let pairing = {
        let (code, id) = (code.clone(), id.clone());
        std::thread::spawn(move || start_pairing(&addr.to_string(), &code, &id, "phone"))
    };
    until(vcx, "the digits are asked", |cx| {
        node("pair-digits", cx).is_some()
    });
    let pending = pairing.join().unwrap().unwrap();
    let (_, digits) = node("pair-digits", vcx).unwrap();
    assert_eq!(digits, pending.digits(), "both sides show the same digits");
    let stored = std::thread::spawn(move || pending.confirm(&device).map(|fp| (fp, device)));
    click("pair-match", vcx);
    until(vcx, "the rights are asked", |cx| {
        node("pair-right-edit", cx).is_some()
    });
    let (_, view) = node("pair-right-view", vcx).unwrap();
    assert!(!view.is_empty());
    // Only `view` is preset; `ui` is its own unticked right with its line (behaviour 7, AK-8).
    assert_eq!(checked("pair-right-view", vcx), Some(true));
    assert_eq!(checked("pair-right-edit", vcx), Some(false));
    assert_eq!(checked("pair-right-ui", vcx), Some(false));
    assert!(
        node("pair-right-ui", vcx)
            .unwrap()
            .1
            .contains("its own right")
    );
    click("pair-right-edit", vcx);
    click("pair-confirm", vcx);
    let (_, device) = stored.join().unwrap().unwrap();
    until(vcx, "the dialog says it is paired", |cx| {
        node("pair-result", cx).is_some()
    });

    let t = connect_known(&addr.to_string(), &device, &id, "phone").unwrap();
    let mut s = ClientSession::open(t, project.to_str().unwrap(), "test", "paired", None).unwrap();
    assert_eq!(s.info.rights, ["view", "edit"]);
    assert_eq!(s.open_doc("a.txt").unwrap().text(), "hello\n");
    until(vcx, "the device is listed as connected", |cx| {
        bench.read_with(cx, |b, _| {
            b.remote_access_state()
                .is_some_and(|a| a.devices.len() == 1)
        })
    });
    click("pair-close", vcx);

    // The status bar says a device is connected and opens the device list (behaviours 10, 11).
    until(vcx, "the status item", |cx| {
        node("remote-access-status-text", cx).is_some_and(|(_, n)| n.contains("1 device connected"))
    });
    click("remote-access-status", vcx);
    let fp = fingerprint(&id.public);
    let row = |cx: &mut VisualTestContext| node(&format!("device-row-{fp}"), cx).map(|(_, n)| n);
    let shown = row(vcx).expect("the device is listed");
    assert!(
        shown.contains("view, edit")
            && shown.contains("connected")
            && shown.contains("last seen just now"),
        "{shown}"
    );
    assert_eq!(
        bench.read_with(vcx, |b, _| b.devices_last_seen(&fp)),
        Some("last seen just now".to_owned())
    );

    // Clearing a right ends the device's session within a second (SPEC-0324 behaviour 8).
    click(&format!("device-rights-{fp}"), vcx);
    click(&format!("device-right-{fp}-edit"), vcx);
    let end = Instant::now() + Duration::from_secs(3);
    while s.connected() && Instant::now() < end {
        s.pump(Duration::from_millis(50));
    }
    assert!(!s.connected(), "the narrowed device's session ended");
    let shown = row(vcx).unwrap();
    assert!(shown.contains("· view ·"), "{shown}");

    // `ui` is its own checkbox in the list too; ticking it stores `ui` and nothing else, and a
    // widening applies at once (behaviour 11, AK-8).
    let ui = format!("device-right-{fp}-ui");
    assert_eq!(checked(&ui, vcx), Some(false));
    click(&ui, vcx);
    assert_eq!(checked(&ui, vcx), Some(true));
    let shown = row(vcx).unwrap();
    assert!(shown.contains("· view, ui ·"), "{shown}");
    let t = connect_known(&addr.to_string(), &device, &id, "phone").unwrap();
    let widened =
        ClientSession::open(t, project.to_str().unwrap(), "test", "paired", None).unwrap();
    assert_eq!(widened.info.rights, ["view", "ui"]);
    drop(widened);

    // Both changes are in the device's log once and in words (SPEC-0321 AK-39, AK-14).
    click(&format!("device-log-{fp}"), vcx);
    let mut told: Vec<String> = (0..20)
        .filter_map(|i| node(&format!("device-log-line-{i}"), vcx).map(|(_, n)| n))
        .collect();
    told.retain(|l| l.starts_with("Rights changed in the window "));
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[0].ends_with(": view, edit → view"), "{told:?}");
    assert!(told[1].ends_with(": view → view, ui"), "{told:?}");

    // Revoke asks once, then revokes.
    click(&format!("device-revoke-{fp}"), vcx);
    assert_eq!(
        node(&format!("device-revoke-{fp}"), vcx).unwrap().1,
        "Revoke now: click again"
    );
    click(&format!("device-revoke-{fp}"), vcx);
    assert_eq!(
        bench.read_with(vcx, |b, _| b.devices_shown()),
        Some(Vec::new())
    );
    // The log says once who revoked it (SPEC-0321 AK-37).
    let log = ferris_idea_pairing::audit::read_log(&root.join("config"), Some(&fp), 1000);
    let revoked = log.iter().filter(|l| l["method"] == "device.revoked");
    let by: Vec<_> = revoked.map(|l| l["peer"].clone()).collect();
    assert_eq!(by, ["window"]);
    // The handshake itself may finish; the listener then closes the connection.
    let refused = match connect_known(&addr.to_string(), &device, &id, "phone") {
        Err(_) => true,
        Ok(t) => ClientSession::open(t, project.to_str().unwrap(), "test", "paired", None).is_err(),
    };
    assert!(refused, "a revoked device is refused");
    click("devices-close", vcx);

    // Turn Remote Access Off stops the listener (behaviour 11).
    menu("Remote.AccessOff", vcx);
    assert!(bench.read_with(vcx, |b, _| b.remote_access_state().is_none()));
    assert!(node("remote-access-status", vcx).is_none());

    // *They don't match* stores nothing on either side (behaviour 6, AK-3).
    let served = || {
        Store::open_file(Side::Serve, &root.join("config/remote"))
            .unwrap()
            .devices()
            .unwrap()
    };
    let before = served().len();
    menu("Remote.PairDevice", vcx);
    let (_, other, _, pending) = device_enters_code(&bench, &root.join("mismatch"), "tablet", vcx);
    let refused = std::thread::spawn(move || (pending.confirm(&other).is_err(), other));
    click("pair-mismatch", vcx);
    let (refused, other) = refused.join().unwrap();
    assert!(refused, "a mismatch pairs nothing");
    assert!(
        other.hosts().unwrap().is_empty(),
        "the device pinned no host"
    );
    assert_eq!(served().len(), before, "the window stored no device");
    click("pair-close", vcx);
    // Another program still has a copy of the port: the window says so and does not claim that
    // everything is closed (behaviour 12a).
    let copy = copy_of_listener(bench.read_with(vcx, |b, _| b.remote_access_state().unwrap().addr));
    menu("Remote.AccessOff", vcx);
    let told = bench.read_with(vcx, |b, _| b.notifications());
    let held = |n: &Notification| n.kind == Kind::Error && n.text.contains("could not be closed");
    assert!(told.iter().any(held), "{told:?}");
    drop(copy);

    // A QR pairing shows a symbol whose node names no link (AK-5).
    menu("Remote.PairDevice", vcx);
    click("pair-use-qr", vcx);
    click("pair-start", vcx);
    until(vcx, "the QR symbol is shown", |cx| {
        node("pair-qr", cx).is_some()
    });
    let (_, name) = node("pair-qr", vcx).unwrap();
    assert_eq!(name, "Pairing QR code");
    let (_, last) = node("pair-last", vcx).expect("what to do with the symbol");
    assert!(last.contains("scan the QR image"), "{last}");
    assert!(!last.contains("link"), "no link is shown: {last}");
    assert!(node("pair-code", vcx).is_none());
    click("pair-close", vcx);
    menu("Remote.AccessOff", vcx);

    a_revoked_devices_run_ends(&bench, &root, vcx);

    // A device paired with the preset has `view` only; closing the window ends its session
    // with `window-closed` in the audit log, and nothing listens any more (behaviour 12, AK-4).
    menu("Remote.PairDevice", vcx);
    let (addr, last, id, pending) = device_enters_code(&bench, &root.join("last"), "tablet", vcx);
    let stored = std::thread::spawn(move || pending.confirm(&last).map(|_| last));
    click("pair-match", vcx);
    until(vcx, "the rights are asked", |cx| {
        node("pair-confirm", cx).is_some()
    });
    click("pair-confirm", vcx);
    let last = stored.join().unwrap().unwrap();
    click("pair-close", vcx);
    let t = connect_known(&addr.to_string(), &last, &id, "tablet").unwrap();
    let mut s = ClientSession::open(t, project.to_str().unwrap(), "test", "paired", None).unwrap();
    assert_eq!(s.info.rights, ["view"]);
    device_works_on_the_open_window(&bench, &project, &fingerprint(&id.public), &mut s, vcx);
    assert!(s.connected());
    until(vcx, "the window knows of the device's save", |cx| {
        bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .is_some_and(|e| !e.read(cx).state.buffer.is_modified())
        })
    });
    assert!(
        vcx.simulate_close(),
        "nothing unsaved keeps the window open"
    );
    let end = Instant::now() + Duration::from_secs(3);
    while s.connected() && Instant::now() < end {
        s.pump(Duration::from_millis(50));
    }
    assert!(
        !s.connected(),
        "closing the window ended the device's session"
    );
    let audit = std::fs::read_to_string(root.join("config/remote/audit.jsonl")).unwrap();
    assert!(audit.contains("window-closed"), "{audit}");
    assert!(
        std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_err(),
        "nothing listens after the window closed"
    );
}
