//! `SPEC-0026` v6 behaviours 7 to 9 (AK-7 to AK-11) and `SPEC-0317` v32 detail 39 (AK-58): saving over a
//! text another program wrote asks, in a plain window and in one whose files a session holds.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use gpui::{TestAppContext, VisualTestContext};

use ferris_idea_editor::documents::{DocumentChange, DocumentEdit, DocumentRegistry};
use ferris_idea_workbench::WorkbenchView;

use crate::branch_switch::{click_answer, question};
use crate::undo_redo::{Bench, Editor, done, keys, open, text, typed, until};
use crate::undo_redo::{window_of, workspace};

const OTHER: &str = "written elsewhere\n";

fn disk(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap()
}

/// `a.txt` open with "x" typed before "alpha", and another text of another program on disk; with
/// `noticed` the window has heard of that text already.
fn clash(
    tag: &str,
    in_process: bool,
    noticed: bool,
    cx: &mut TestAppContext,
) -> (PathBuf, Bench, Editor, &'static mut VisualTestContext) {
    let root = workspace(
        &format!("asks-{tag}-{in_process}-{noticed}"),
        &[("a.txt", "alpha\n"), ("b.txt", "beta\n")],
    );
    let (bench, cx) = window_of(&root, in_process, cx);
    let file = root.join("a.txt");
    let editor = open(&bench, cx, &file);
    typed(cx, "x");
    let live = bench.read_with(cx, |b, _| b.remote_live());
    if let Some(live) = &live {
        until(cx, "the session has what was typed", |_| {
            live.with(|l| l.session().doc("a.txt").is_some_and(|d| d.modified))
        });
    }
    std::fs::write(&file, OTHER).unwrap();
    if noticed {
        match &live {
            Some(live) => until(cx, "the session saw the change", |_| {
                live.with(|l| l.session().doc("a.txt").is_some_and(|d| d.disk_changed))
            }),
            None => editor.update(cx, |e, cx| e.check_disk_now(cx)),
        }
    }
    (root, bench, editor, cx)
}

/// AK-7, SPEC-0317 AK-58: however often ⌘S is pressed, the other text stays on disk, whether the
/// window had heard of it or not, and the question has Cancel selected.
#[gpui::test]
fn saving_never_overwrites_without_an_answer(cx: &mut TestAppContext) {
    for (in_process, noticed) in [(false, true), (false, false), (true, true), (true, false)] {
        let (root, bench, editor, cx) = clash("never", in_process, noticed, cx);
        let file = root.join("a.txt");
        for press in 1..=2 {
            keys(cx, "cmd-s");
            // The session saves beside the window.
            for _ in 0..20 {
                std::thread::sleep(std::time::Duration::from_millis(10));
                cx.executor()
                    .advance_clock(std::time::Duration::from_millis(50));
                cx.run_until_parked();
            }
            let at = format!("session {in_process}, noticed {noticed}, press {press}");
            assert_eq!(disk(&file), OTHER, "{at}");
            let selected = question(&bench, cx).map(|(_, selected)| selected);
            assert_eq!(selected.as_deref(), Some("Cancel"), "{at}");
        }
        keys(cx, "enter");
        assert_eq!(question(&bench, cx), None);
        assert_eq!(disk(&file), OTHER);
        assert!(editor.read_with(cx, |e, _| e.is_modified()));
        drop(bench);
        done(&root);
    }
}

/// What the answer place says.
fn answer(bench: &Bench, cx: &mut VisualTestContext) -> String {
    let answer = bench.read_with(cx, |b, _| b.status_answer());
    answer.map(|a| a.text).unwrap_or_default()
}

fn asked(bench: &Bench, cx: &mut VisualTestContext, file: &str) {
    until(cx, "the question", |cx| question(bench, cx).is_some());
    let said = format!("Not saved: another program changed {file}. Your text is still here");
    assert_eq!(question(bench, cx), Some((said, "Cancel".into())));
}

/// AK-8, SPEC-0317 AK-59: Compare, Overwrite and Load by keyboard and by mouse; "Decide…" asks again.
#[gpui::test]
fn each_answer_does_what_it_says(cx: &mut TestAppContext) {
    // The rows from the top; Cancel, the fourth, is selected.
    let (compare, overwrite, load) = (0, 1, 2);
    for (in_process, mouse) in [(false, false), (false, true), (true, false), (true, true)] {
        let choose = |cx: &mut VisualTestContext, row: usize| match mouse {
            true => click_answer(cx, row),
            false => keys(cx, &format!("{} enter", vec!["up"; 3 - row].join(" "))),
        };
        let (root, bench, editor, cx) = clash(&format!("answers-{mouse}"), in_process, false, cx);
        let file = root.join("a.txt");
        keys(cx, "cmd-s");
        asked(&bench, cx, "a.txt");
        choose(cx, compare);
        assert!(bench.read_with(cx, |b, _| b.diff_view().is_some()));
        assert_eq!(disk(&file), OTHER);
        keys(cx, "escape");
        assert!(bench.read_with(cx, |b, _| b.diff_view().is_none()));
        // The answer stands, and its button asks again.
        let said = answer(&bench, cx);
        assert!(said.starts_with("Not saved: "), "{said}");
        keys(cx, "alt-cmd-a");
        asked(&bench, cx, "a.txt");

        // Changed once more since the question: it asks again about the new text.
        std::fs::write(&file, "a third text\n").unwrap();
        choose(cx, overwrite);
        asked(&bench, cx, "a.txt");
        assert_eq!(disk(&file), "a third text\n");
        choose(cx, overwrite);
        until(cx, "the text is written", |_| disk(&file) == "xalpha\n");
        until(cx, "the editor is saved", |cx| {
            !editor.read_with(cx, |e, _| e.is_modified())
        });
        assert_eq!(question(&bench, cx), None);

        bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
        typed(cx, "y");
        let mine = text(&editor, cx);
        assert_ne!(mine, disk(&file), "typed into the editor");
        std::fs::write(&file, OTHER).unwrap();
        keys(cx, "cmd-s");
        asked(&bench, cx, "a.txt");
        choose(cx, load);
        until(cx, "the other text is loaded", |cx| {
            text(&editor, cx) == OTHER && !editor.read_with(cx, |e, _| e.is_modified())
        });
        assert_eq!(disk(&file), OTHER);
        keys(cx, "cmd-z");
        assert_eq!(
            text(&editor, cx),
            mine,
            "one step brings the typed text back"
        );
        drop(bench);
        done(&root);
    }
}

/// AK-9: Save All writes the other files and asks about the changed ones in turn.
#[gpui::test]
fn save_all_asks_about_each_changed_file(cx: &mut TestAppContext) {
    for in_process in [false, true] {
        let files = [("a.txt", "a\n"), ("b.txt", "b\n"), ("c.txt", "c\n")];
        let root = workspace(&format!("asks-all-{in_process}"), &files);
        let (bench, cx) = window_of(&root, in_process, cx);
        for (name, _) in files {
            open(&bench, cx, &root.join(name));
            typed(cx, "x");
        }
        for name in ["a.txt", "b.txt"] {
            std::fs::write(root.join(name), OTHER).unwrap();
        }
        bench.update_in(cx, |b, window, cx| b.menu_action("SaveAll", window, cx));
        for _ in 0..2 {
            until(cx, "a question", |cx| question(&bench, cx).is_some());
            keys(cx, "up up enter");
        }
        for (name, old) in files {
            let new = format!("x{old}");
            until(cx, name, |_| disk(&root.join(name)) == new);
        }
        assert_eq!(question(&bench, cx), None);
        drop(bench);
        done(&root);
    }
}

/// AK-10: what saves without the user asks nothing and writes nothing over the other text, also the
/// second time; the answer names the file and "Decide…" asks.
#[gpui::test]
fn what_saves_by_itself_never_overwrites(cx: &mut TestAppContext) {
    for (in_process, noticed) in [(false, true), (false, false), (true, true), (true, false)] {
        let (root, bench, editor, cx) = clash("itself", in_process, noticed, cx);
        let file = root.join("a.txt");
        for _ in 0..2 {
            bench.update(cx, |b, cx| b.save_on_deactivation(cx));
            cx.run_until_parked();
            assert_eq!(question(&bench, cx), None);
            assert_eq!(disk(&file), OTHER);
            let said = answer(&bench, cx);
            assert!(said.starts_with("Not saved automatically: "), "{said}");
            // Closing, quitting and starting a run save this way.
            let left = bench.update(cx, |b, cx| b.save_all_editors(cx));
            let unsaved = bench.read_with(cx, |b, cx| b.remote_unsaved_names(cx).len());
            assert_eq!(left.len() + unsaved, 1);
            assert_eq!(disk(&file), OTHER);
        }
        assert!(editor.read_with(cx, |e, _| e.is_modified()));
        keys(cx, "alt-cmd-a");
        asked(&bench, cx, "a.txt");
        drop(bench);
        done(&root);
    }
}

/// AK-10: also while the session is busy an automatic save that saved nothing says so: with the reason
/// when the session answers in time, else at least with the file.
#[gpui::test]
fn a_busy_session_never_hides_that_nothing_was_saved(cx: &mut TestAppContext) {
    use std::sync::atomic::{AtomicBool, Ordering};
    let ms = std::time::Duration::from_millis;
    // Held the whole time, then free every other 5 ms.
    for (i, whole) in [true, false, false, false, false].into_iter().enumerate() {
        let (root, bench, _editor, cx) = clash(&format!("busy-{i}"), true, false, cx);
        let live = bench.read_with(cx, |b, _| b.remote_live()).unwrap();
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let (held, is_held) = std::sync::mpsc::channel();
        let other = std::thread::spawn({
            let stop = stop.clone();
            move || {
                while !stop.load(Ordering::SeqCst) {
                    live.with(|_| {
                        let _ = held.send(());
                        std::thread::sleep(ms(5));
                        while whole && !stop.load(Ordering::SeqCst) {
                            std::thread::sleep(ms(1));
                        }
                    });
                    std::thread::sleep(ms(5));
                }
            }
        });
        is_held.recv().unwrap();
        // The session is free again before the window draws.
        let said = bench.update(cx, |b, cx| {
            b.save_on_deactivation(cx);
            stop.store(true, Ordering::SeqCst);
            b.status_answer().map(|a| a.text).unwrap_or_default()
        });
        other.join().unwrap();
        let begins = match whole {
            true => "Not saved when the window lost the focus: a.txt",
            false => "Not saved automatically: another program changed a.txt",
        };
        assert!(said.starts_with(begins), "{said:?}");
        assert_eq!(disk(&root.join("a.txt")), OTHER);
        drop(bench);
        done(&root);
    }
}

/// AK-11: an agent's edit that would be saved is refused with the reason; the same edit on the text
/// read again is taken.
#[gpui::test]
fn an_agents_save_over_the_other_text_is_refused(cx: &mut TestAppContext) {
    let root = workspace("asks-agent", &[("a.txt", "alpha\n")]);
    let (bench, cx) = window_of(&root, false, cx);
    let file = root.join("a.txt");
    let editor = open(&bench, cx, &file);
    let edit = |cx: &mut VisualTestContext| {
        let key = DocumentRegistry::key(&file);
        let revision = DocumentRegistry::global().get(&key).unwrap().revision;
        let edit = DocumentEdit {
            path: key,
            revision,
            text: "agent\n".into(),
            save: true,
        };
        let change = DocumentChange {
            edits: vec![edit],
            name: None,
            on_disk: Vec::new(),
        };
        let done = cx.update(|_, cx| WorkbenchView::edit_documents_in(&change, cx));
        cx.run_until_parked();
        done.map(|_| ()).map_err(|(_, why)| why)
    };
    std::fs::write(&file, OTHER).unwrap();
    let why = edit(cx).unwrap_err();
    assert!(why.starts_with("another program changed the file"), "{why}");
    assert_eq!((disk(&file).as_str(), &*text(&editor, cx)), (OTHER, OTHER));
    edit(cx).unwrap();
    assert_eq!(disk(&file), "agent\n");

    // Unsaved text of the user, and a call that saves every file it changes.
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    typed(cx, "x");
    std::fs::write(&file, OTHER).unwrap();
    let mine = text(&editor, cx);
    for _ in 0..2 {
        edit(cx).unwrap_err();
        assert_eq!(disk(&file), OTHER);
        assert_eq!(text(&editor, cx), mine);
    }
    drop(bench);
    done(&root);
}
