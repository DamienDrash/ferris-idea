//! `SPEC-0317` v15.6 AK-26: a project in Safe Mode refuses to run its configuration on both
//! paths, the local window and the `local://` window. A test binary of its own, because Safe
//! Mode is switched on for the whole process (`ferris_idea_core::trust::enforce`).

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

/// An untrusted project with one run configuration, and settings of its own.
fn scratch(tag: &str, cx: &mut TestAppContext) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-local-safe-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project/.ferris-idea")).unwrap();
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(
        dir.join("project/.ferris-idea/run.toml"),
        "[[run]]\nname = \"hello\"\ncommand = [\"echo\", \"parity\"]\n",
    )
    .unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    dir
}

/// The window of `dir/project`: a local window, or the one `open_project` opens in-process.
fn open_window(
    dir: &Path,
    in_process: bool,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let root = dir.join("project");
    let (handle, bench) = if in_process {
        ferris_idea_remote::local::set_host_functions(std::sync::Arc::new(|backend| {
            ferris_idea_host::bind(backend, ferris_idea_host::HostOptions::default());
        }));
        assert!(
            cx.update(|cx| ferris_idea_workbench::project_windows::open_project(&root, cx))
                .unwrap()
        );
        let shown = root.display().to_string();
        let bench = cx
            .update(|cx| {
                ferris_idea_workbench::project_windows::workbenches(cx)
                    .into_iter()
                    .find(|b| b.read(cx).remote_project().is_some_and(|(_, f)| f == shown))
            })
            .expect("the in-process window");
        let handle = cx.update(|cx| {
            cx.windows()
                .into_iter()
                .find(|h| {
                    h.downcast::<WorkbenchView>()
                        .and_then(|w| w.root(cx).ok())
                        .is_some_and(|r| r == bench)
                })
                .expect("its window")
        });
        (handle, bench)
    } else {
        let at = root.clone();
        let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
        let bench = window.root(cx).unwrap();
        (window.into(), bench)
    };
    let vcx = VisualTestContext::from_window(handle, cx).into_mut();
    vcx.simulate_resize(gpui::size(px(1372.), px(860.)));
    (bench, vcx)
}

/// Safe Mode, the selected configuration, what Run says, and whether anything ran.
fn script(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Vec<String> {
    let mut seen = vec![format!(
        "safe mode: {}",
        bench.read_with(cx, |b, _| b.safe_mode())
    )];
    bench.update(cx, |b, cx| b.select_run_configuration("hello", cx));
    bench.update_in(cx, |b, window, cx| b.run_selected(window, cx));
    for _ in 0..20 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
    }
    seen.push(format!(
        "status: {}",
        bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned())
    ));
    seen.push(format!(
        "ran: {}",
        bench.read_with(cx, |b, cx| b
            .run_view()
            .and_then(|v| v.read(cx).selected_output().map(|(_, t)| t))
            .is_some_and(|t| t.contains("parity")))
    ));
    seen
}

#[gpui::test]
fn an_untrusted_folder_runs_nothing_on_both_paths(cx: &mut TestAppContext) {
    ferris_idea_core::trust::enforce();
    cx.executor().allow_parking();
    let mut seen = Vec::new();
    let mut dirs = Vec::new();
    for (tag, in_process) in [("local", false), ("store", true)] {
        let dir = scratch(tag, cx);
        let (bench, vcx) = open_window(&dir, in_process, cx);
        seen.push(script(&bench, vcx));
        dirs.push(dir);
    }
    assert_eq!(seen[0], seen[1]);
    assert_eq!(
        seen[0],
        vec![
            "safe mode: true".to_owned(),
            "status: Cannot start hello: Safe mode: this project is not trusted, so nothing in it runs"
                .to_owned(),
            "ran: false".to_owned(),
        ]
    );
    for dir in &dirs {
        let shown = dir.join("project").display().to_string();
        if let Some(live) = ferris_idea_remote::live::find("local://", &shown) {
            let _ = live.close(ferris_idea_remote::Unsaved::Discard);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
