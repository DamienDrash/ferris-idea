//! `SPEC-0322` v15 AK-26 (`SPEC-0091` behaviour 37 in a remote project): a Java Debug session of a
//! remote project's window, with java-debug in jdtls on the (in-process) host, stops at a
//! breakpoint in the stand-in folder; the changed method saved with ⌘S ("Saved on host") is built
//! for hot swap and offered as Reload Changed Classes, the reload goes through the remote session
//! and the program runs the new code. Before v15 the remote save skipped the hot swap (window check
//! of 2026-12-04, M6.13). Skipped without jdtls or java-debug.

#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_remote::inprocess::{InProcessProject, Setup};
use ferris_idea_remote::{LiveProject, Timing};
use ferris_idea_workbench::DebugState;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, WindowHandle, px};

const APP: &str = "public class App {
    static int value() {
        return 1;
    }

    public static void main(String[] args) {
        int before = 0;
        System.out.println(\"value \" + value());
    }
}
";

/// Line of `int before = 0;` in [`APP`], counted from 0 as the editor does.
const STOP: usize = 6;

/// Lets the window's frame loop and the host's threads run until `done` holds.
fn until(
    cx: &mut VisualTestContext,
    secs: u64,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting until {what}");
}

fn console(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, cx| {
        b.debug_view()
            .map(|v| v.read(cx).console().to_owned())
            .unwrap_or_default()
    })
}

fn paused(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> bool {
    bench.read_with(cx, |b, cx| {
        b.debug_view()
            .is_some_and(|v| matches!(v.read(cx).state(), DebugState::Paused(_)))
    })
}

#[gpui::test]
fn a_java_source_saved_on_the_host_is_hot_swapped(cx: &mut TestAppContext) {
    if !ferris_idea_languages::java_debug::java_debug_usable()
        || ferris_idea_languages::servers::resolve(ferris_idea_languages::LanguageId::Java).is_err()
    {
        assert!(
            ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
            "jdtls or java-debug missing"
        );
        eprintln!("skipped: jdtls or java-debug is missing");
        return;
    }
    let dir = std::env::temp_dir().join(format!("ferris-idea-rhotswap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let project = dir.join("project");
    std::fs::write(project.join("App.java"), APP).unwrap();
    // The host runs the project's code (`SPEC-0317` v2 detail 12).
    ferris_idea_core::trust::trust_for_process(&project);
    let settings = dir.join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    let setup: Setup = Arc::new(|b| {
        ferris_idea_host::bind(
            b,
            ferris_idea_host::HostOptions {
                language_servers: false,
                ..ferris_idea_host::HostOptions::default()
            },
        );
    });
    let opened = InProcessProject::open_with(
        "hotswap-host",
        &project,
        &dir.join("state"),
        Duration::from_secs(600),
        None,
        Duration::ZERO,
        Some(setup),
    )
    .unwrap();
    let live = LiveProject::start(Box::new(opened), Timing::default());
    let handle = cx
        .update(|cx| ferris_idea_workbench::open_live_window(live.clone(), cx))
        .unwrap();
    let window: WindowHandle<WorkbenchView> = handle.downcast().unwrap();
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(handle, cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));

    let file: PathBuf = bench.read_with(cx, |b, _| b.remote_local_path("App.java").unwrap());
    bench.update_in(cx, |b, window, cx| b.open(&file, window, cx));
    until(cx, 60, "App.java opens from the host", |cx| {
        bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .is_some_and(|e| e.read(cx).state.buffer.text() == APP)
        })
    });
    let editor = bench.read_with(cx, |b, _| b.active_editor_entity().unwrap());
    editor.update(cx, |e, cx| e.toggle_breakpoint(STOP, cx));

    // Debug (no run configuration selected): the file's main class on the host.
    bench.update_in(cx, |b, window, cx| b.debug_selected(window, cx));
    until(cx, 240, "the session stops at the breakpoint", |cx| {
        paused(&bench, cx)
    });

    // ⌘S of the changed method: saved on the host, built there, offered for reloading.
    let at = APP.find("return 1;").unwrap() + "return ".len();
    editor.update(cx, |e, cx| {
        e.replace_ranges(&[(at..at + 1, "2".into())], cx);
        e.run_action("SaveDocument", cx);
    });
    until(cx, 60, "the file is saved on the host", |_| {
        std::fs::read_to_string(project.join("App.java")).is_ok_and(|t| t.contains("return 2;"))
    });
    until(
        cx,
        120,
        "the saved change offers Reload Changed Classes",
        |cx| {
            bench.read_with(cx, |b, cx| {
                b.debug_view()
                    .is_some_and(|v| !v.read(cx).code_changed().is_empty())
            })
        },
    );
    assert!(
        console(&bench, cx).contains("[Ferris IDEA] Code changed"),
        "{}",
        console(&bench, cx)
    );

    // Reload Changed Classes goes through the remote session.
    bench.update(cx, |b, cx| {
        let v = b.debug_view().unwrap();
        assert!(v.update(cx, |v, cx| v.reload_classes(cx)));
    });
    until(cx, 120, "the class is reloaded", |cx| {
        console(&bench, cx)
            .lines()
            .any(|l| l.starts_with("[Ferris IDEA] Reloaded ") && l.contains("App"))
    });
    bench.update_in(cx, |b, window, cx| b.menu_action("Resume", window, cx));
    until(cx, 120, "the program runs the new code", |cx| {
        console(&bench, cx).contains("value 2")
    });
    bench.update_in(cx, |b, window, cx| b.menu_action("Stop", window, cx));
    cx.run_until_parked();
    let _ = std::fs::remove_dir_all(&dir);
}
