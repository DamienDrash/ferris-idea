//! `SPEC-0317` v16.1 AK-28: Remote Development lists This Computer (`local://`) before the SSH
//! hosts; choosing it puts the host and the home folder into the field, and a folder typed after
//! it opens as the `local://` window, `<folder> — This Computer`.

#![cfg(target_os = "macos")]

use std::time::Duration;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use ferris_idea_workbench::{this_computer_field, this_computer_row};
use gpui::{TestAppContext, VisualTestContext, px};

/// SPEC-0317 v16.1 AK-28.
#[gpui::test]
fn remote_development_opens_a_folder_of_this_computer(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    // Never the user's own SSH configuration: the window lists the hosts of a file of its own.
    ferris_idea_remote::testing::isolate_ssh();
    let dir =
        std::env::temp_dir().join(format!("ferris-idea-this-computer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("start")).unwrap();
    std::fs::create_dir_all(dir.join("here")).unwrap();
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("here/a.txt"), "alpha\n").unwrap();
    let ssh_config = dir.join("ssh_config");
    std::fs::write(&ssh_config, "Host buildbox\n  HostName 127.0.0.1\n").unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    ferris_idea_remote::local::set_host_functions(std::sync::Arc::new(|backend| {
        ferris_idea_host::bind(backend, ferris_idea_host::HostOptions::default());
    }));
    let start = dir.join("start");
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&start, cx));
    let bench = window.root(cx).unwrap();
    let vcx = VisualTestContext::from_window(window.into(), cx).into_mut();
    vcx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update(vcx, |b, _| {
        b.set_remote_ssh(vec!["-F".into(), ssh_config.display().to_string()])
    });

    bench.update_in(vcx, |b, window, cx| b.open_remote_development(window, cx));
    vcx.run_until_parked();
    let view = bench
        .read_with(vcx, |b, _| b.remote_view())
        .expect("Remote Development");
    let texts = view.read_with(vcx, |v, _| v.texts());
    let this = texts
        .iter()
        .position(|t| *t == this_computer_row())
        .unwrap_or_else(|| panic!("no This Computer row in {texts:?}"));
    // Before every SSH host: only recent projects come first, the configuration's host after it.
    assert!(
        texts[..this].iter().all(|t| t.starts_with("Recent: ")),
        "{texts:?}"
    );
    assert!(
        texts[this + 1..].iter().any(|t| t.contains("buildbox")),
        "{texts:?}"
    );

    // Choosing it fills the field with the host and the home folder.
    view.update(vcx, |v, cx| {
        assert!(v.select_text(&this_computer_row()));
        v.press("enter", cx);
    });
    vcx.run_until_parked();
    assert_eq!(
        view.read_with(vcx, |v, cx| v.field_text(cx)),
        this_computer_field()
    );
    assert!(this_computer_field().starts_with("local:// /"));

    // A folder typed after the host opens as the `local://` window.
    let here = dir.join("here").display().to_string();
    view.update(vcx, |v, cx| {
        v.type_field(&format!("local:// {here}"), cx);
        v.press("enter", cx);
    });
    let mut opened = None;
    for _ in 0..600 {
        vcx.executor().advance_clock(Duration::from_millis(50));
        vcx.run_until_parked();
        opened = vcx.update(|_, cx| {
            ferris_idea_workbench::project_windows::workbenches(cx)
                .into_iter()
                .find(|b| {
                    b.read(cx)
                        .remote_project()
                        .is_some_and(|(h, f)| h == "local://" && f == here)
                })
        });
        if opened.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let opened = opened.expect("the local:// window opened");
    vcx.update(|_, cx| {
        assert_eq!(
            opened.read(cx).remote_title().as_deref(),
            Some("here — This Computer")
        );
        assert!(!opened.read(cx).files_elsewhere());
    });
    if let Some(live) = ferris_idea_remote::live::find("local://", &here) {
        let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
