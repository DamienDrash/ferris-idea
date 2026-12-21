//! `SPEC-0317` v18 AK-31: the local folders of this process's windows are the workspaces of one
//! set. Two folders opened with `open_project` each list both workspaces; when one window's
//! project closes, the other lists only its own.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext};

fn window_of(root: &Path, cx: &mut TestAppContext) -> Entity<WorkbenchView> {
    let shown = root.display().to_string();
    cx.update(|cx| {
        ferris_idea_workbench::project_windows::workbenches(cx)
            .into_iter()
            .find(|b| b.read(cx).remote_project().is_some_and(|(_, f)| f == shown))
            .expect("the in-process window")
    })
}

fn wait(cx: &mut TestAppContext, what: &str, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    for _ in 0..600 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting until {what}");
}

fn ids(bench: &Entity<WorkbenchView>, cx: &mut TestAppContext) -> Vec<String> {
    let mut ids = bench.read_with(cx, |b, _| b.remote_workspace_ids());
    ids.sort();
    ids
}

/// SPEC-0317 v18 AK-31.
#[gpui::test]
fn local_folders_share_one_workspace_set(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir: PathBuf =
        std::env::temp_dir().join(format!("ferris-idea-local-set-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for d in ["alpha", "beta", "settings"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    let dir = dir.canonicalize().unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    ferris_idea_remote::local::set_host_functions(std::sync::Arc::new(|backend| {
        ferris_idea_host::bind(backend, ferris_idea_host::HostOptions::default());
    }));
    let (alpha, beta) = (dir.join("alpha"), dir.join("beta"));
    for root in [&alpha, &beta] {
        assert!(
            cx.update(|cx| ferris_idea_workbench::project_windows::open_project(root, cx))
                .unwrap()
        );
    }
    let (a, b) = (window_of(&alpha, cx), window_of(&beta, cx));
    let both = vec!["alpha".to_owned(), "beta".to_owned()];
    wait(cx, "both windows list both workspaces", |cx| {
        ids(&a, cx) == both && ids(&b, cx) == both
    });

    // Beta's project closes: alpha lists only itself.
    let live = ferris_idea_remote::live::find("local://", &beta.display().to_string())
        .expect("beta's project");
    live.close(ferris_idea_remote::Unsaved::Discard).unwrap();
    wait(cx, "alpha lists only itself", |cx| ids(&a, cx) == ["alpha"]);

    if let Some(live) = ferris_idea_remote::live::find("local://", &alpha.display().to_string()) {
        let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
