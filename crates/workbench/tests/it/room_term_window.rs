//! `SPEC-0323` v29 AK-90 in two real windows of the test harness on one backend: the owner shares a
//! terminal for watching, then for typing, and stops, with clicks alone and with keys alone; the
//! other window lists it, opens it, types only while it may, and closing its tab leaves the shell
//! running. The room, the host's terminals and the shells are real.

#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_remote::inprocess::{InProcessProject, Setup};
use ferris_idea_remote::{LiveProject, Timing, Unsaved};
use ferris_idea_session::{Backend, Peer, Right};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use serde_json::{Value, json};

pub(crate) fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        cx.executor().advance_clock(Duration::from_millis(60));
        draw(cx);
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out: {what}");
}

pub(crate) fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Clicks the last control with this id in view.
pub(crate) fn click(id: &str, cx: &mut VisualTestContext) {
    draw(cx);
    let at = cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let shown = tree.iter().filter(|n| n.test_id() == Some(id));
        let r = shown
            .filter_map(|n| n.visible_bounds)
            .filter(|r| r.w > 0. && r.h > 0.)
            .last()?;
        Some(point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)))
    });
    let at = at.unwrap_or_else(|| panic!("no control {id} in view"));
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// The test id of the focused control.
fn focused(cx: &mut VisualTestContext) -> String {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        let on = tree.focused().and_then(|n| n.test_id());
        on.unwrap_or_default().to_owned()
    })
}

pub(crate) fn action(id: &str, bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    cx.run_until_parked();
}

fn screen(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, cx| {
        b.terminal().map_or(String::new(), |t| t.read(cx).text())
    })
}

fn labels(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Vec<String> {
    bench.read_with(cx, |b, cx| b.terminal_tab_labels(cx))
}

fn rows(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Vec<String> {
    bench.read_with(cx, |b, _| b.shared_terminals())
}

fn mode(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Option<&'static str> {
    bench.read_with(cx, |b, cx| b.terminal_mode(cx))
}

/// Types `echo <word>-$((n+1))`, whose result is on no screen that only shows what was typed.
fn echo(word: &str, n: u32, cx: &mut VisualTestContext) {
    cx.simulate_input(&format!("echo {word}-$(({n}+1))"));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

pub(crate) struct Room {
    dir: PathBuf,
    pub(crate) ada: LiveProject,
    pub(crate) rita: LiveProject,
}

impl Room {
    /// Ada's room on a real backend, with Rita in it as `role`.
    pub(crate) fn open(name: &str, role: &str, cx: &mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        semantics::set_consumer(semantics::Consumer::SelfTest, true);
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-room-term-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let project = dir.join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(dir.join("settings")).unwrap();
        std::fs::write(project.join("only-one.txt"), "completed by tab\n").unwrap();
        let dir = dir.canonicalize().unwrap();
        let project = dir.join("project");
        ferris_idea_core::trust::trust_for_process(&project);
        cx.update(|cx| {
            cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
            cx.set_global(ThemeFile(dir.join("settings/theme")));
            cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
            cx.set_global(RemoteStateDir(dir.join("remote")));
        });
        let backend: Arc<Mutex<Option<Backend>>> = Arc::default();
        let kept = Arc::clone(&backend);
        let setup: Setup = Arc::new(move |b| {
            ferris_idea_session::room::bind(b, ferris_idea_session::room::RoomConfig::default());
            let options = ferris_idea_host::HostOptions {
                language_servers: false,
                shell: Some("/bin/bash".into()),
                ..ferris_idea_host::HostOptions::default()
            };
            ferris_idea_host::bind(b, options);
            *kept.lock().unwrap() = Some(b.clone());
        });
        let ada = InProcessProject::open_fixed_with(
            &format!("room-term-{name}-ada"),
            &project,
            &dir.join("state"),
            Duration::from_secs(600),
            None,
            Duration::ZERO,
            Some(setup),
        )
        .unwrap();
        let ada = LiveProject::start(Box::new(ada), Timing::default());
        ada.call("room.create", json!({"name": "demo"})).unwrap();
        let link = ada.call("room.share", json!({"role": "viewer"})).unwrap()["link"].clone();
        let b = backend.lock().unwrap().clone().expect("the backend");
        let peer = Peer {
            name: "ssh:rita@10.0.0.7".into(),
            rights: Right::ALL.to_vec(),
        };
        let host = format!("room-term-{name}-rita");
        let rita = InProcessProject::open_on(&b, &host, &project, peer).unwrap();
        let rita = LiveProject::start(Box::new(rita), Timing::default());
        rita.call("room.join", json!({"link": link})).unwrap();
        if role != "viewer" {
            let person = json!({"person": "ssh:rita", "role": role});
            ada.call("room.set_role", person).unwrap();
        }
        Self { dir, ada, rita }
    }

    /// A window on `live` that is in the room as `role`.
    pub(crate) fn show(
        live: &LiveProject,
        role: &str,
        cx: &mut TestAppContext,
    ) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
        let handle = cx
            .update(|cx| ferris_idea_workbench::open_live_window(live.clone(), cx))
            .unwrap();
        let window = handle.downcast::<WorkbenchView>().unwrap();
        let bench = window.root(cx).unwrap();
        let vcx = VisualTestContext::from_window(handle, cx).into_mut();
        vcx.simulate_resize(gpui::size(px(1372.), px(900.)));
        until(vcx, "the window is in the room", |cx| {
            bench.read_with(cx, |b, _| {
                b.room_view().and_then(|v| v.own_role()) == Some(role)
            })
        });
        (bench, vcx)
    }

    fn terminals(&self) -> Vec<Value> {
        let list = self
            .ada
            .host_call("term.list", json!({}), Duration::from_secs(10));
        list.unwrap()["terminals"].as_array().unwrap().clone()
    }

    pub(crate) fn end(self) {
        let _ = self.rita.close(Unsaved::Discard);
        let _ = self.ada.close(Unsaved::Discard);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const TERMINAL: &str = "ActivateTerminalToolWindow";

#[gpui::test]
fn a_terminal_is_shared_for_watching_then_for_typing_and_not_any_more(cx: &mut TestAppContext) {
    let room = Room::open("share", "runner", cx);
    let (theirs, rx) = Room::show(&room.rita, "runner", cx);
    let (own, ax) = Room::show(&room.ada, "admin", cx);

    // With clicks alone. Nothing is shared by itself.
    action(TERMINAL, &own, ax);
    until(ax, "Ada's shell runs", |cx| mode(&own, cx) == Some("off"));
    action(TERMINAL, &theirs, rx);
    until(rx, "Rita's own shell runs", |cx| {
        mode(&theirs, cx) == Some("off")
    });
    assert!(rows(&theirs, rx).is_empty());
    echo("one", 41, ax);
    until(ax, "Ada's shell answers", |cx| {
        screen(&own, cx).contains("one-42")
    });

    click("term-share-read", ax);
    until(ax, "the host shares it", |cx| {
        mode(&own, cx) == Some("read")
    });
    until(rx, "Rita's window lists it", |cx| {
        rows(&theirs, cx).iter().any(|r| r.contains("watch only"))
    });
    click("term-open-shared-0", rx);
    until(rx, "Rita sees what Ada's shell said", |cx| {
        screen(&theirs, cx).contains("one-42")
    });
    let tabs = labels(&theirs, rx);
    assert!(
        tabs.len() == 2 && tabs[1].starts_with("Terminal ("),
        "{tabs:?}"
    );
    // Typing goes nowhere yet, now or later.
    echo("two", 42, rx);

    click("term-share-write", ax);
    until(rx, "Rita's window knows that she may type", |cx| {
        rows(&theirs, cx)
            .iter()
            .any(|r| r.contains("watch and type"))
    });
    echo("three", 43, rx);
    for (bench, x) in [(&own, &mut *ax), (&theirs, &mut *rx)] {
        until(x, "what Rita typed ran in Ada's shell", |cx| {
            screen(bench, cx).contains("three-44")
        });
        assert!(!screen(bench, x).contains("two-"), "{}", screen(bench, x));
    }

    // Rita's tab only stops watching.
    click("terminal-tab-close", rx);
    until(rx, "her tab is closed", |cx| labels(&theirs, cx).len() == 1);
    echo("four", 44, ax);
    until(ax, "Ada's shell goes on", |cx| {
        screen(&own, cx).contains("four-45")
    });
    assert_eq!(rows(&theirs, rx).len(), 1, "still shared");

    click("term-open-shared-0", rx);
    until(rx, "Rita sees it again", |cx| {
        screen(&theirs, cx).contains("four-45")
    });
    click("term-share-off", ax);
    until(rx, "Rita's tab says so, and nothing is listed", |cx| {
        rows(&theirs, cx).is_empty() && labels(&theirs, cx)[1].contains("not shared any more")
    });
    assert!(screen(&theirs, rx).contains("four-45"), "it stays");
    assert!(mode(&own, ax) == Some("off"));

    // With keys alone. The shell's Tab completes, so the action takes the focus to the strip.
    ax.simulate_input("cat only");
    ax.simulate_keystrokes("tab enter");
    until(ax, "Tab completed the name in the shell", |cx| {
        screen(&own, cx).contains("completed by tab")
    });
    action("Terminal.ShareInRoom", &own, ax);
    assert_eq!(focused(ax), "term-share-off");
    ax.simulate_keystrokes("shift-tab");
    assert_eq!(focused(ax), "term-strip-back");
    ax.simulate_keystrokes("tab tab space");
    assert_eq!(focused(ax), "term-share-read");
    until(rx, "listed again", |cx| rows(&theirs, cx).len() == 1);
    ax.simulate_keystrokes("tab enter");
    until(rx, "Rita may type again", |cx| {
        rows(&theirs, cx)
            .iter()
            .any(|r| r.contains("watch and type"))
    });
    action("Terminal.ShareInRoom", &theirs, rx);
    assert_eq!(focused(rx), "term-open-shared-0");
    rx.simulate_keystrokes("enter");
    until(rx, "Rita sees the shell", |cx| {
        screen(&theirs, cx).contains("completed by tab")
    });
    echo("five", 45, rx);
    until(ax, "Rita's keys reach the shell", |cx| {
        screen(&own, cx).contains("five-46")
    });
    let before = labels(&theirs, rx).len();
    rx.simulate_keystrokes("cmd-w");
    until(rx, "her tab is closed with keys", |cx| {
        labels(&theirs, cx).len() == before - 1
    });
    // Escape goes back to the shell, which is still there.
    ax.simulate_keystrokes("escape");
    echo("six", 46, ax);
    until(ax, "Ada's shell has the keys again", |cx| {
        screen(&own, cx).contains("six-47")
    });

    // A shell that ends leaves the list.
    ax.simulate_input("exit");
    ax.simulate_keystrokes("enter");
    until(rx, "the ended shell is not listed", |cx| {
        rows(&theirs, cx).is_empty()
    });
    room.end();
}

#[gpui::test]
fn a_viewer_opens_the_window_for_others_terminals_alone(cx: &mut TestAppContext) {
    let room = Room::open("viewer", "viewer", cx);
    let (theirs, rx) = Room::show(&room.rita, "viewer", cx);
    let (own, ax) = Room::show(&room.ada, "admin", cx);
    action(TERMINAL, &own, ax);
    until(ax, "Ada's shell runs", |cx| mode(&own, cx) == Some("off"));
    click("term-share-write", ax);
    until(rx, "Rita's window lists it", |cx| {
        rows(&theirs, cx).len() == 1
    });

    // No shell of her own is tried; the first control has the focus.
    action(TERMINAL, &theirs, rx);
    assert!(labels(&theirs, rx).is_empty());
    assert_eq!(focused(rx), "term-open-shared-0");
    rx.simulate_keystrokes("enter");
    echo("one", 41, ax);
    until(rx, "Rita sees the shell", |cx| {
        screen(&theirs, cx).contains("one-42")
    });
    // Whatever Ada allows, a viewer's typing runs nothing.
    echo("two", 42, rx);
    echo("three", 43, ax);
    until(ax, "Ada's shell answers", |cx| {
        screen(&own, cx).contains("three-44")
    });
    assert!(!screen(&own, ax).contains("two-"));
    assert_eq!(room.terminals().len(), 1);
    room.end();
}

/// The menu bar's *Share Terminal in Room…* without a terminal in front: it opens one, or shows the
/// hidden one, and puts the keys on the strip above it.
#[gpui::test]
fn the_menu_bar_action_brings_a_shell_and_its_strip_to_the_front(cx: &mut TestAppContext) {
    let room = Room::open("menu", "viewer", cx);
    let (theirs, rx) = Room::show(&room.rita, "viewer", cx);
    let (own, ax) = Room::show(&room.ada, "admin", cx);

    // No terminal yet.
    action("Terminal.ShareInRoom", &own, ax);
    until(ax, "a shell runs, not shared", |cx| {
        mode(&own, cx) == Some("off")
    });
    assert_eq!(focused(ax), "term-share-off");

    // Hidden: from the strip the tool window's key goes to the shell, then hides it.
    action(TERMINAL, &own, ax);
    action(TERMINAL, &own, ax);
    assert!(focused(ax) != "term-share-off");
    action("Terminal.ShareInRoom", &own, ax);
    assert_eq!(focused(ax), "term-share-off");
    assert_eq!(labels(&own, ax).len(), 1, "the same shell");
    ax.simulate_keystrokes("tab space");
    until(rx, "listed", |cx| rows(&theirs, cx).len() == 1);
    room.end();
}
