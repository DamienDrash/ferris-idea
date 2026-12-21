//! `SPEC-0317` v16.2 AK-29: a `local://` window opens and changes files of every encoding as a
//! local window does. A Latin-1 file, a file with a byte order mark and a read-only file open with
//! their encoding and attribute; line separators of an open file are converted and saved; adding a
//! byte order mark and making a file read-only work on an open file; Force Refresh compares an open
//! file with the disk. The same script runs on a
//! local window and on the window `open_project` opens through the in-process path, and both end
//! the same.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

type Bench = Entity<WorkbenchView>;

fn scratch(tag: &str, cx: &mut TestAppContext) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-local-file-props-{tag}-{}",
        std::process::id()
    ));
    if dir.exists() {
        let _ = std::process::Command::new("chmod")
            .args(["-R", "u+w"])
            .arg(&dir)
            .status();
        let _ = std::fs::remove_dir_all(&dir);
    }
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let root = dir.join("project");
    std::fs::write(root.join("latin.txt"), b"caf\xe9\n").unwrap();
    std::fs::write(root.join("bom.txt"), b"\xEF\xBB\xBFhi\n").unwrap();
    std::fs::write(root.join("ro.txt"), "ro\n").unwrap();
    let mut perms = std::fs::metadata(root.join("ro.txt"))
        .unwrap()
        .permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(root.join("ro.txt"), perms).unwrap();
    std::fs::write(root.join("plain.txt"), "one\ntwo\n").unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    dir
}

fn wait(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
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

/// Opens `file` and waits until its editor is the active one with `text`; answers its encoding
/// and whether it takes no edits.
fn open(bench: &Bench, cx: &mut VisualTestContext, file: &Path, text: &str) -> String {
    bench.update_in(cx, |b, window, cx| {
        b.open(file, window, cx);
        b.focus_editor(window, cx);
    });
    let what = format!("{} is open with {text:?}", file.display());
    let now = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, cx| {
            format!(
                "{:?} {:?} {:?}",
                b.active_path(),
                b.active_editor_entity()
                    .map(|e| e.read(cx).state.buffer.text()),
                b.status_note()
            )
        })
    };
    let mut tries = 0;
    wait(cx, &what, |cx| {
        tries += 1;
        if tries == 599 {
            eprintln!("now: {}", now(cx));
        }
        bench.read_with(cx, |b, cx| {
            b.active_path().as_deref() == Some(file)
                && b.active_editor_entity()
                    .is_some_and(|e| e.read(cx).state.buffer.text() == text)
        })
    });
    bench.read_with(cx, |b, cx| {
        let e = b.active_editor_entity().unwrap();
        let e = e.read(cx);
        format!("{} read-only {}", e.encoding().label(), e.is_read_only())
    })
}

fn act(bench: &Bench, cx: &mut VisualTestContext, id: &str) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    cx.run_until_parked();
}

fn status(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned())
}

fn script(bench: &Bench, root: &Path, cx: &mut VisualTestContext) -> Vec<String> {
    let mut seen = Vec::new();
    seen.push(format!(
        "latin: {}",
        open(bench, cx, &root.join("latin.txt"), "café\n")
    ));
    seen.push(format!(
        "bom: {}",
        open(bench, cx, &root.join("bom.txt"), "hi\n")
    ));
    seen.push(format!(
        "ro: {}",
        open(bench, cx, &root.join("ro.txt"), "ro\n")
    ));

    // Another program changes an open file; Force Refresh compares it with the disk.
    std::fs::write(root.join("latin.txt"), b"caf\xe9!\n").unwrap();
    bench.update(cx, |b, cx| b.force_refresh(cx));
    cx.run_until_parked();
    seen.push(format!("refresh: {}", status(bench, cx)));
    seen.push(format!(
        "latin again: {}",
        open(bench, cx, &root.join("latin.txt"), "café!\n")
    ));

    // Line separators of an open file, then saved.
    let plain = root.join("plain.txt");
    seen.push(format!("plain: {}", open(bench, cx, &plain, "one\ntwo\n")));
    act(bench, cx, "ConvertToWindowsLineSeparators");
    seen.push(format!("crlf: {}", status(bench, cx)));
    cx.simulate_keystrokes("cmd-s");
    wait(cx, "the converted file is saved", |_| {
        std::fs::read(&plain).ok().as_deref() == Some(b"one\r\ntwo\r\n".as_slice())
    });

    // A byte order mark for the open file.
    act(bench, cx, "AddBom");
    wait(cx, "the mark is written", |_| {
        std::fs::read(&plain).is_ok_and(|b| b.starts_with(b"\xEF\xBB\xBFone\r\n"))
    });
    seen.push(format!("bom added: {}", status(bench, cx)));
    seen.push(format!(
        "plain now: {}",
        open(bench, cx, &plain, "one\r\ntwo\r\n")
    ));

    // The open file becomes read-only.
    act(bench, cx, "ToggleReadOnlyAttribute");
    seen.push(format!("read-only: {}", status(bench, cx)));
    seen.push(format!(
        "plain read-only: {} {}",
        ferris_idea_core::file_properties::is_read_only(&plain).unwrap(),
        open(bench, cx, &plain, "one\r\ntwo\r\n")
    ));
    seen
}

fn open_window(
    dir: &Path,
    in_process: bool,
    cx: &mut TestAppContext,
) -> (Bench, &'static mut VisualTestContext) {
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

fn remove(dir: &Path) {
    let _ = std::process::Command::new("chmod")
        .args(["-R", "u+w"])
        .arg(dir)
        .status();
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-0317 v16.2 AK-29.
#[gpui::test]
fn files_of_every_encoding_and_their_properties_work_on_both_paths(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let local = scratch("local", cx);
    let (bench, vcx) = open_window(&local, false, cx);
    let on_local = script(&bench, &local.join("project"), vcx);
    let store = scratch("store", cx);
    let (bench, vcx) = open_window(&store, true, cx);
    let on_store = script(&bench, &store.join("project"), vcx);

    assert_eq!(on_local, on_store);
    let shown = store.join("project").display().to_string();
    if let Some(live) = ferris_idea_remote::live::find("local://", &shown) {
        let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    }
    remove(&local);
    remove(&store);
    assert_eq!(
        on_local,
        [
            "latin: windows-1252 read-only false",
            "bom: UTF-8 BOM read-only false",
            "ro: UTF-8 read-only true",
            "refresh: Force Refresh: 3 open files compared with the disk, Git state and run configurations read again",
            "latin again: windows-1252 read-only false",
            "plain: UTF-8 read-only false",
            "crlf: Line separators changed to CRLF: 2 line breaks in plain.txt",
            "bom added: plain.txt was converted to UTF-8 BOM",
            "plain now: UTF-8 BOM read-only false",
            "read-only: plain.txt is now read-only",
            "plain read-only: true UTF-8 BOM read-only true",
        ]
    );
}
