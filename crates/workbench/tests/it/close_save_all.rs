//! Save All when a window, a project or the program closes (`SPEC-0317` v31 detail 38, AK-58): what
//! the editor shows is on the disk before anything ends, also what was typed while the session was
//! busy; what is not saved keeps the window open and is named.

#![cfg(target_os = "macos")]

use std::path::Path;
use std::thread::JoinHandle;
use std::time::Duration;

use ferris_idea_session::Recovery;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::project_windows::QuitsInHarness;
use gpui::{AnyWindowHandle, Keystroke, TestAppContext, VisualTestContext};

use crate::restore_offer::{change, done, scratch, settle, window};
use crate::undo_redo::{Bench, Editor, open, text, typed, until};

const WAYS: [&str; 3] = ["window", "project", "quit"];

/// Asks to close in one of [`WAYS`]. The question's default is Save All.
fn ask(way: &str, bench: &Bench, cx: &mut VisualTestContext) {
    match way {
        "window" => assert!(!cx.simulate_close(), "the window asks first"),
        "project" => bench.update_in(cx, |b, window, cx| {
            b.menu_action("CloseProject", window, cx)
        }),
        _ => cx.update(|_, cx| WorkbenchView::quit(cx)),
    }
    cx.run_until_parked();
    let save = bench.read_with(cx, |b, _| b.drawn_question().map(|q| q.buttons[0].clone()));
    assert!(save.is_some_and(|b| b.starts_with("Save All")), "{way}");
}

/// Return in `window`, which may be gone afterwards.
fn enter(window: AnyWindowHandle, cx: &mut VisualTestContext) {
    let app: &mut TestAppContext = cx;
    app.dispatch_keystroke(window, Keystroke::parse("enter").unwrap());
    app.run_until_parked();
}

/// Whether the window closed, or the program quit. Quitting also looks at the files other tests of
/// this process hold unsaved: a notice that does not name a file of `dir` is theirs.
fn ended(way: &str, dir: &Path, bench: &Bench, cx: &mut VisualTestContext) -> bool {
    let app: &mut TestAppContext = cx;
    if way != "quit" {
        return app.windows().is_empty();
    }
    // A file of an open project is named relative to it, one of another test by its whole path.
    let whole = dir.join("project/a.txt").display().to_string();
    let ours = ["a.txt", "project/a.txt", &whole];
    app.update(|cx| {
        let notice = bench.read(cx).drawn_question();
        cx.global::<QuitsInHarness>().0.get() > 0
            || notice.is_some_and(|q| {
                let mut named = q.detail.split([' ', ',', '\n']);
                !named.any(|n| ours.contains(&n))
            })
    })
}

/// What keeps the window open, as the window says it.
fn said(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, _| match b.drawn_question() {
        Some(q) => q.detail.clone(),
        None => b.status_note().unwrap_or_default().to_owned(),
    })
}

fn disk(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("project/a.txt")).unwrap()
}

fn start(dir: &Path, cx: &mut TestAppContext) -> (Bench, Editor, &'static mut VisualTestContext) {
    let (bench, cx) = window(dir, cx);
    let editor = open(&bench, cx, &dir.join("project/a.txt"));
    editor.update(cx, |e, cx| e.select_range(0..0, cx));
    typed(cx, "new ");
    (bench, editor, cx)
}

fn end(dir: &Path, cx: &mut VisualTestContext) {
    done(dir);
    let app: &mut TestAppContext = cx;
    for w in app.windows() {
        let _ = app.update(|cx| w.update(cx, |_, window, _| window.remove_window()));
    }
}

/// Keeps the session of `dir` busy for `ms`; it is when this returns.
fn busy(dir: &Path, ms: u64) -> JoinHandle<()> {
    let folder = dir.join("project").display().to_string();
    let live = ferris_idea_remote::live::find("local://", &folder).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let held = std::thread::spawn(move || {
        live.with(|_| {
            tx.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(ms));
        })
    });
    rx.recv().unwrap();
    held
}

/// Types one key while the session is busy; no look of the window follows.
fn last_key(dir: &Path, cx: &mut VisualTestContext) {
    settle(cx);
    let held = busy(dir, 300);
    cx.simulate_input("X");
    held.join().unwrap();
}

#[gpui::test]
fn everything_is_on_the_disk_when_it_ends(cx: &mut TestAppContext) {
    for way in WAYS {
        let dir = scratch(&format!("all-{way}"), cx);
        let (bench, _editor, cx) = start(&dir, cx);
        ask(way, &bench, cx);
        enter(cx.windows()[0], cx);
        assert!(ended(way, &dir, &bench, cx), "{way}");
        assert_eq!(disk(&dir), "new first\n", "{way}");
        end(&dir, cx);
    }
}

/// The last key was typed while the session was busy, and it is busy again at Save All.
#[gpui::test]
fn the_last_key_typed_into_a_busy_session_is_saved(cx: &mut TestAppContext) {
    for way in WAYS {
        let dir = scratch(&format!("last-{way}"), cx);
        let (bench, _editor, cx) = start(&dir, cx);
        last_key(&dir, cx);
        ask(way, &bench, cx);
        let held = busy(&dir, 700);
        enter(cx.windows()[0], cx);
        held.join().unwrap();
        assert!(ended(way, &dir, &bench, cx), "{way}");
        assert_eq!(disk(&dir), "new Xfirst\n", "{way}");
        end(&dir, cx);
    }
}

/// A session that stays busy: the save gives up instead of waiting, nothing ends, the file is named,
/// text and recovery copy stay. The next Save All saves.
#[gpui::test]
fn a_session_that_stays_busy_keeps_everything_open(cx: &mut TestAppContext) {
    for way in WAYS {
        let dir = scratch(&format!("stays-{way}"), cx);
        let (bench, editor, cx) = start(&dir, cx);
        last_key(&dir, cx);
        ask(way, &bench, cx);
        let held = busy(&dir, 8000);
        // Had the save waited for the session, it would have saved here and ended. (The drawing after
        // it does wait, for the remote access state, so the time says nothing about the save.)
        let stroke = Keystroke::parse("enter").unwrap();
        cx.update(|window, cx| window.dispatch_keystroke(stroke, cx));
        assert!(!ended(way, &dir, &bench, cx), "{way}");
        assert!(said(&bench, cx).contains("a.txt"), "{way}");
        assert_eq!(text(&editor, cx), "new Xfirst\n");
        assert!(editor.read_with(cx, |e, _| e.is_modified()), "{way}");
        held.join().unwrap();
        settle(cx);
        until(cx, "the copy has the last key", |_| {
            Recovery::list(&dir.join("remote/recovery"))
                .iter()
                .any(|c| c.text == "new Xfirst\n")
        });
        if way != "window" {
            enter(cx.windows()[0], cx); // OK of the notice
        }
        ask(way, &bench, cx);
        enter(cx.windows()[0], cx);
        assert_eq!(disk(&dir), "new Xfirst\n", "{way}");
        assert!(ended(way, &dir, &bench, cx), "{way}");
        drop(editor);
        end(&dir, cx);
    }
}

/// The file changed on the disk: the save is refused, the other program's text stays.
#[gpui::test]
fn a_refused_save_keeps_everything_open(cx: &mut TestAppContext) {
    for way in WAYS {
        let dir = scratch(&format!("refused-{way}"), cx);
        let (bench, cx) = window(&dir, cx);
        let editor = change(&dir, &bench, cx, "a.txt", "new ");
        std::fs::write(dir.join("project/a.txt"), "theirs\n").unwrap();
        ask(way, &bench, cx);
        enter(cx.windows()[0], cx);
        assert!(!ended(way, &dir, &bench, cx), "{way}");
        assert!(said(&bench, cx).contains("a.txt"), "{way}");
        assert_eq!(disk(&dir), "theirs\n", "{way}");
        assert_eq!(text(&editor, cx), "new first\n", "{way}");
        drop(editor);
        end(&dir, cx);
    }
}

/// Two windows with unsaved text: quitting saves both, closing one leaves the other alone.
#[gpui::test]
fn two_windows(cx: &mut TestAppContext) {
    for way in WAYS {
        let one = scratch(&format!("two-1-{way}"), cx);
        let (first, _e1, cx1) = start(&one, cx);
        let two = one.join("second");
        std::fs::create_dir_all(two.join("project/.ferris-idea")).unwrap();
        for f in ["a.txt", "b.txt", ".ferris-idea/editor-tabs.json"] {
            std::fs::copy(one.join("project").join(f), two.join("project").join(f)).unwrap();
        }
        let mut outer = cx1.clone();
        let (second, _e2, cx2) = start(&two, &mut outer);
        let asked = if way == "quit" { &first } else { &second };
        ask_in(way, asked, &second, cx2);
        let at = if way == "quit" { &mut *cx1 } else { &mut *cx2 };
        let handle = at.update(|window, _| window.window_handle());
        enter(handle, at);
        assert_eq!(disk(&two), "new first\n", "{way}");
        if way == "quit" {
            assert!(ended(way, &one, &first, cx1));
            assert_eq!(disk(&one), "new first\n");
        } else {
            assert_eq!(cx1.windows().len(), 1, "{way}: the first window stays");
            assert_eq!(disk(&one), "first\n");
        }
        done(&two);
        end(&one, cx1);
    }
}

/// [`ask`] in the window of `bench`; the question is drawn in that of `asked`.
fn ask_in(way: &str, asked: &Bench, bench: &Bench, cx: &mut VisualTestContext) {
    if way == "quit" {
        cx.update(|_, cx| WorkbenchView::quit(cx));
        cx.run_until_parked();
        assert!(asked.read_with(cx, |b, _| b.drawn_question().is_some()));
    } else {
        ask(way, bench, cx);
    }
}

/// Types into a file beside the project folder, the only unsaved one unless `inside` is changed too.
fn outside(
    dir: &Path,
    inside: bool,
    cx: &mut TestAppContext,
) -> (Bench, &'static mut VisualTestContext) {
    let (bench, cx) = window(dir, cx);
    if inside {
        change(dir, &bench, cx, "a.txt", "new ");
    }
    let file = dir.join("outside.txt");
    std::fs::write(&file, "old\n").unwrap();
    let editor = open(&bench, cx, &file);
    editor.update(cx, |e, cx| e.select_range(0..0, cx));
    typed(cx, "new ");
    (bench, cx)
}

/// A file outside the project folder is asked about and saved like one inside, by every way of
/// closing (`SPEC-0094` v12 behaviour 7): Close Project closed the window and dropped its text.
#[gpui::test]
fn a_file_outside_the_project_is_asked_about(cx: &mut TestAppContext) {
    for way in WAYS {
        let dir = scratch(&format!("outside-{way}"), cx);
        let (bench, cx) = outside(&dir, false, cx);
        ask(way, &bench, cx);
        assert!(said(&bench, cx).contains("outside.txt"), "{way}");
        enter(cx.windows()[0], cx);
        assert!(ended(way, &dir, &bench, cx), "{way}");
        let saved = std::fs::read_to_string(dir.join("outside.txt")).unwrap();
        assert_eq!(saved, "new old\n", "{way}");
        end(&dir, cx);
    }
}

/// The question names each unsaved file once, the one in the project and the one outside of it.
#[gpui::test]
fn the_question_names_each_file_once(cx: &mut TestAppContext) {
    for way in WAYS {
        let dir = scratch(&format!("once-{way}"), cx);
        let (bench, cx) = outside(&dir, true, cx);
        ask(way, &bench, cx);
        let detail = said(&bench, cx);
        for file in ["a.txt", "outside.txt"] {
            // Quitting also names files other tests of this process hold unsaved.
            let ours = detail.lines().filter(|l| {
                l.ends_with(file) && (way != "quit" || !l.contains('/') || l.contains("once-quit"))
            });
            assert_eq!(ours.count(), 1, "{way}, {file}:\n{detail}");
        }
        end(&dir, cx);
    }
}
