//! `SPEC-0068` v14 behaviour 36 (AK-23) and `SPEC-0231` v5 behaviour 1 (AK-10), in the window of a
//! project on another computer (the host runs in this process): the same question as in a local
//! window, and with a clash HEAD, the host's disk and the text on both sides stay as they are.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ferris_idea_host::HostOptions;
use ferris_idea_remote::inprocess::{InProcessProject, Setup};
use ferris_idea_remote::{LiveProject, Timing, Unsaved};
use ferris_idea_session::Backend;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{TestAppContext, VisualTestContext, WindowHandle, px};

use crate::branch_switch::untouched;
use crate::branch_switch::{QUESTION, change, choose, click_answer, disk, head, project, question};
use crate::undo_redo::{Bench, keys, status, text, until};

/// A project of a host and its window.
pub(crate) struct Remote {
    root: PathBuf,
    own: PathBuf,
    live: LiveProject,
    backend: Backend,
    pub(crate) bench: Bench,
}

impl Remote {
    pub(crate) fn open(
        root: &Path,
        cx: &mut TestAppContext,
    ) -> (Self, &'static mut VisualTestContext) {
        cx.executor().allow_parking();
        let own = root.with_extension("own");
        let _ = std::fs::remove_dir_all(&own);
        std::fs::create_dir_all(&own).unwrap();
        cx.update(|cx| {
            cx.set_global(IdeSettingsFile(own.join("settings.toml")));
            cx.set_global(ThemeFile(own.join("theme")));
            cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
            cx.set_global(RemoteStateDir(own.join("remote")));
        });
        let bound: Arc<Mutex<Option<Backend>>> = Arc::default();
        let kept = Arc::clone(&bound);
        let setup: Setup = Arc::new(move |b| {
            *kept.lock().unwrap() = Some(b.clone());
            let options = HostOptions {
                language_servers: false,
                ..HostOptions::default()
            };
            ferris_idea_host::bind(b, options);
        });
        let hold = Duration::from_secs(600);
        let state = own.join("state");
        let opened = InProcessProject::open_with(
            "switch-host",
            root,
            &state,
            hold,
            None,
            Duration::ZERO,
            Some(setup),
        );
        let live = LiveProject::start(Box::new(opened.unwrap()), Timing::default());
        let handle = cx
            .update(|cx| ferris_idea_workbench::open_live_window(live.clone(), cx))
            .unwrap();
        let window: WindowHandle<WorkbenchView> = handle.downcast().unwrap();
        let bench = window.root(cx).unwrap();
        let cx = VisualTestContext::from_window(handle, cx).into_mut();
        cx.simulate_resize(gpui::size(px(1372.), px(860.)));
        cx.run_until_parked();
        assert!(bench.read_with(cx, |b, _| b.files_elsewhere()));
        let me = Self {
            root: root.to_path_buf(),
            own,
            live,
            backend: bound.lock().unwrap().take().unwrap(),
            bench,
        };
        (me, cx)
    }

    pub(crate) fn file(&self, name: &str, cx: &mut VisualTestContext) -> PathBuf {
        let path = self.bench.read_with(cx, |b, _| b.remote_local_path(name));
        path.unwrap()
    }

    /// Chooses `branch` and waits for the question.
    fn asked(&self, branch: &str, log: bool, cx: &mut VisualTestContext) {
        choose(&self.bench, cx, branch, log);
        until(cx, "the program asks", |cx| {
            question(&self.bench, cx).is_some()
        });
        let asked = question(&self.bench, cx).unwrap();
        assert_eq!(asked, (QUESTION.to_owned(), "Cancel".to_owned()));
    }

    pub(crate) fn done(self) {
        let _ = self.live.close(Unsaved::Discard);
        let _ = std::fs::remove_dir_all(&self.own);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[gpui::test]
fn a_clash_on_the_host_changes_nothing_and_asks(cx: &mut TestAppContext) {
    for log in [false, true] {
        let Some(root) = project(&format!("host-clash-{log}")) else {
            return;
        };
        let (host, cx) = Remote::open(&root, cx);
        let file = host.file("Discount.java", cx);
        // The first time the host has not heard of the text yet.
        let editor = change(&host.bench, cx, &file);
        for answer in ["enter", "escape", "click"] {
            host.asked("other", log, cx);
            untouched(&root, &editor, cx);
            match answer {
                "click" => click_answer(cx, 2),
                key => keys(cx, key),
            }
            assert_eq!(question(&host.bench, cx), None);
            assert_eq!(status(&host.bench, cx), QUESTION);
            untouched(&root, &editor, cx);
            until(cx, "the host has the text", |_| {
                let doc = host.backend.document("Discount.java");
                doc.is_some_and(|d| d.modified && d.text.starts_with("new main"))
            });
        }
        // Show both versions only shows.
        for by_keys in [false, true] {
            host.asked("other", log, cx);
            match by_keys {
                true => keys(cx, "up up enter"),
                false => click_answer(cx, 0),
            }
            until(cx, "both versions are shown", |cx| {
                host.bench.read_with(cx, |b, _| b.diff_view().is_some())
            });
            let diff = host.bench.read_with(cx, |b, _| b.diff_view()).unwrap();
            let title = diff.read_with(cx, |d, _| d.title().to_owned());
            assert_eq!(title, "Discount.java (other)");
            untouched(&root, &editor, cx);
            keys(cx, "escape");
        }
        drop(editor);
        host.done();
    }
}

#[gpui::test]
fn unsaved_text_on_the_host_comes_along_and_is_named(cx: &mut TestAppContext) {
    let Some(root) = project("host-along") else {
        return;
    };
    let (host, cx) = Remote::open(&root, cx);
    let file = host.file("notes.txt", cx);
    let editor = change(&host.bench, cx, &file);
    choose(&host.bench, cx, "other", false);
    until(cx, "the switch is said", |cx| {
        status(&host.bench, cx) == "Checked out other; unsaved text came along: notes.txt"
    });
    assert_eq!(question(&host.bench, cx), None);
    assert_eq!(
        (head(&root), disk(&root)),
        ("other".into(), "main\n\nend other\n".into())
    );
    assert_eq!(text(&editor, cx), "new notes\n");
    assert!(editor.read_with(cx, |e, _| e.is_modified()));
    let saved = std::fs::read_to_string(root.join("notes.txt")).unwrap();
    assert_eq!(saved, "notes\n", "nothing was saved on the way");
    drop(editor);
    host.done();
}

#[gpui::test]
fn changes_put_aside_come_back_on_the_host(cx: &mut TestAppContext) {
    for by_keys in [true, false] {
        let Some(root) = project(&format!("host-aside-{by_keys}")) else {
            return;
        };
        ferris_idea_core::trust::trust_for_process(&root);
        let (host, cx) = Remote::open(&root, cx);
        let file = host.file("Discount.java", cx);
        let editor = change(&host.bench, cx, &file);
        host.asked("other", false, cx);
        match by_keys {
            true => keys(cx, "up enter"),
            false => click_answer(cx, 1),
        }
        until(cx, "the changes are back", |cx| {
            status(&host.bench, cx).contains("done")
        });
        let said = status(&host.bench, cx);
        assert!(said.contains("saved first: Discount.java"), "{said}");
        assert!(said.contains("restored"), "{said}");
        let both = "new main\n\nend other\n";
        assert_eq!((head(&root), disk(&root)), ("other".into(), both.into()));
        until(cx, "the editor shows it", |cx| text(&editor, cx) == both);
        drop(editor);
        host.done();
    }
}
