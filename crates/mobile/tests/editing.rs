//! Working on a paired host's files from the phone (`SPEC-0326` v4 AK-16 to AK-20, AK-24): the
//! host's folder, resuming, editing with conflicts and undo, over the real channel.
#![cfg(unix)]

mod common;

use std::sync::Arc;

use common::{Host, HostSetup, core, pair, start_host_with};
use ferris_idea_mobile::{MobileCore, MobileError, Reconnection, RemoteProject, SaveOutcome};
use ferris_idea_session::{Op, Right};

fn host(grant: &[Right]) -> Host {
    start_host_with(HostSetup {
        grant: grant.to_vec(),
        ..HostSetup::default()
    })
}

fn opened(grant: &[Right]) -> (Host, Arc<MobileCore>, Arc<RemoteProject>) {
    let host = host(grant);
    let (_vault, core) = core();
    pair(&core, &host);
    let project = Arc::clone(&core)
        .open_project(host.address(), String::new())
        .unwrap();
    (host, core, project)
}

const README: &str = "# hello from the host\n";

#[test]
fn ak16_the_host_folder_is_opened_without_naming_it() {
    let host = host(&[Right::View]);
    let (_vault, core) = core();
    pair(&core, &host);
    assert_eq!(core.hosts().unwrap()[0].folder, None);
    let project = Arc::clone(&core)
        .open_project(host.address(), String::new())
        .unwrap();
    assert_eq!(project.root(), host.folder());
    assert_eq!(project.name(), "project");
    assert_eq!(core.hosts().unwrap()[0].folder, Some(host.folder()));
    // Naming another folder is still refused (SPEC-0324 behaviour 2).
    let e = Arc::clone(&core)
        .open_project(host.address(), "/".to_owned())
        .err()
        .unwrap();
    assert!(e.to_string().contains("serves"), "{e}");
    project.disconnect();
    assert!(core.forget_host(host.address()).unwrap());
    assert!(core.hosts().unwrap().is_empty());
}

#[test]
fn ak17_a_dropped_connection_resumes_the_same_session() {
    let (host, _core, project) = opened(&[Right::View, Right::Edit]);
    assert_eq!(project.reconnect().unwrap(), Reconnection::Alive);
    let editor = Arc::clone(&project)
        .open_editor("README.md".to_owned())
        .unwrap();
    assert_eq!(editor.text().unwrap(), README);
    project.drop_connection();
    assert!(!project.is_connected());
    // Typed while the phone was away: kept and sent once after the resume.
    let typed = format!("{README}offline line\n");
    editor.set_text(typed.clone()).unwrap();
    match project.reconnect().unwrap() {
        Reconnection::Resumed { resent, resync } => {
            // The edit was still buffered (0) or in flight (1); either way it lands once.
            assert!(resent <= 1);
            assert!(!resync);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(editor.save(false).unwrap(), SaveOutcome::Saved);
    assert_eq!(host.file("README.md"), typed);
    assert_eq!(project.reconnect().unwrap(), Reconnection::Alive);
    project.disconnect();
}

#[test]
fn ak18_a_session_the_host_ended_is_opened_again_and_reconciled() {
    let (host, _core, project) = opened(&[Right::View, Right::Edit]);
    let same = Arc::clone(&project)
        .open_editor("README.md".to_owned())
        .unwrap();
    let changed = Arc::clone(&project)
        .open_editor("src/main.rs".to_owned())
        .unwrap();
    same.set_text(format!("{README}phone\n")).unwrap();
    changed
        .set_text("fn main() { phone() }\n".to_owned())
        .unwrap();
    project.drop_connection();
    host.end_device_sessions();
    std::fs::write(host.project.join("src/main.rs"), "fn main() { host() }\n").unwrap();
    match project.reconnect().unwrap() {
        Reconnection::Reopened { followed, kept } => {
            assert_eq!(followed, ["README.md"]);
            assert_eq!(kept, ["src/main.rs"]);
        }
        other => panic!("{other:?}"),
    }
    assert!(changed.has_local_version().unwrap());
    assert_eq!(changed.text().unwrap(), "fn main() { phone() }\n");
    assert!(matches!(
        changed.set_text("x".to_owned()),
        Err(MobileError::Unresolved(_))
    ));
    assert_eq!(changed.save(false).unwrap(), SaveOutcome::Conflict);
    assert_eq!(host.file("src/main.rs"), "fn main() { host() }\n");
    assert_eq!(changed.save(true).unwrap(), SaveOutcome::Saved);
    assert_eq!(host.file("src/main.rs"), "fn main() { phone() }\n");
    assert_eq!(same.save(false).unwrap(), SaveOutcome::Saved);
    assert_eq!(host.file("README.md"), format!("{README}phone\n"));
    project.disconnect();
}

#[test]
fn ak19_saving_detects_a_changed_host_file_and_reload_writes_nothing() {
    let (host, _core, project) = opened(&[Right::View, Right::Edit]);
    let editor = Arc::clone(&project)
        .open_editor("README.md".to_owned())
        .unwrap();
    assert!(!editor.is_read_only());
    editor.set_text("first\n".to_owned()).unwrap();
    assert!(editor.is_modified().unwrap());
    assert_eq!(editor.save(false).unwrap(), SaveOutcome::Saved);
    assert_eq!(host.file("README.md"), "first\n");
    assert!(!editor.is_modified().unwrap());

    editor.set_text("second\n".to_owned()).unwrap();
    std::fs::write(host.project.join("README.md"), "from the host\n").unwrap();
    assert_eq!(editor.save(false).unwrap(), SaveOutcome::Conflict);
    assert_eq!(host.file("README.md"), "from the host\n");
    assert_eq!(editor.save(true).unwrap(), SaveOutcome::Saved);
    assert_eq!(host.file("README.md"), "second\n");

    editor.set_text("third\n".to_owned()).unwrap();
    std::fs::write(host.project.join("README.md"), "host again\n").unwrap();
    let before = std::fs::metadata(host.project.join("README.md"))
        .unwrap()
        .modified()
        .unwrap();
    let reloaded = editor.reload().unwrap();
    assert_eq!(reloaded.text, "host again\n");
    assert!(!reloaded.others_unsaved);
    assert_eq!(editor.text().unwrap(), "host again\n");
    let after = std::fs::metadata(host.project.join("README.md"))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(before, after, "a reload writes nothing");
    assert!(!editor.is_modified().unwrap());
    // Not text, not a file.
    let e = Arc::clone(&project)
        .open_editor("blob.bin".to_owned())
        .err()
        .unwrap();
    assert!(matches!(e, MobileError::NotText(_)), "{e}");
    let e = Arc::clone(&project)
        .open_editor("src".to_owned())
        .err()
        .unwrap();
    assert!(matches!(e, MobileError::NotAFile(_)), "{e}");
    editor.close_document().unwrap();
    project.disconnect();
}

#[test]
fn ak20_undo_and_redo_step_through_the_phones_changes_only() {
    let (host, _core, project) = opened(&[Right::View, Right::Edit]);
    let editor = Arc::clone(&project)
        .open_editor("README.md".to_owned())
        .unwrap();
    assert!(!editor.can_undo());
    editor.set_text("a1\n".to_owned()).unwrap();
    editor.set_text("a2\n".to_owned()).unwrap();
    assert_eq!(editor.undo().unwrap().as_deref(), Some("a1\n"));
    assert_eq!(editor.undo().unwrap().as_deref(), Some(README));
    assert_eq!(editor.undo().unwrap(), None);
    assert_eq!(editor.redo().unwrap().as_deref(), Some("a1\n"));
    assert!(editor.can_redo());

    // A reload is a step: undo brings the phone's text back, unsaved.
    std::fs::write(host.project.join("README.md"), "disk\n").unwrap();
    assert_eq!(editor.reload().unwrap().text, "disk\n");
    assert_eq!(editor.undo().unwrap().as_deref(), Some("a1\n"));
    assert!(editor.is_modified().unwrap());
    assert_eq!(editor.save(false).unwrap(), SaveOutcome::Saved);

    // Another client's change clears the history instead of being overwritten.
    host.backend
        .host_edit("README.md", "host", &[insert(0, "X")])
        .unwrap();
    assert!(eventually(|| editor.text().unwrap() == "Xa1\n"));
    assert!(matches!(editor.undo(), Err(MobileError::HistoryCleared(_))));
    assert_eq!(editor.undo().unwrap(), None);

    // A change typed on what the phone showed keeps a change that crossed it.
    host.backend
        .host_edit("README.md", "host", &[insert(0, "Y")])
        .unwrap();
    editor.set_text("Xa1\nmore\n".to_owned()).unwrap();
    assert!(eventually(|| editor.text().unwrap() == "YXa1\nmore\n"));
    assert_eq!(editor.save(false).unwrap(), SaveOutcome::Saved);
    assert_eq!(host.file("README.md"), "YXa1\nmore\n");
    project.disconnect();
}

/// Behaviour 18: the phone's change is computed on the text it was made on, also when another
/// client's change arrives while it is sent. Another client types at the start all the time
/// while the phone adds lines to what it shows; every line of both ends up whole.
#[test]
fn ak20_changes_that_cross_the_phones_keep_both() {
    let (host, _core, project) = opened(&[Right::View, Right::Edit]);
    let editor = Arc::clone(&project)
        .open_editor("README.md".to_owned())
        .unwrap();
    let typing = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let other = {
        let (backend, typing) = (host.backend.clone(), Arc::clone(&typing));
        std::thread::spawn(move || {
            let mut typed = 0usize;
            while typing.load(std::sync::atomic::Ordering::Relaxed) {
                backend
                    .host_edit("README.md", "host", &[insert(0, "Z")])
                    .unwrap();
                typed += 1;
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            typed
        })
    };
    let mut lines = String::new();
    for i in 0..200 {
        let shown = editor.text().unwrap();
        let line = format!("phone line {i}\n");
        lines.push_str(&line);
        editor.set_text(format!("{shown}{line}")).unwrap();
    }
    typing.store(false, std::sync::atomic::Ordering::Relaxed);
    let typed = other.join().unwrap();
    let whole = |t: &str| t.chars().filter(|c| *c == 'Z').count() == typed;
    assert!(
        eventually(|| whole(&editor.text().unwrap())),
        "{}",
        editor.text().unwrap()
    );
    assert_eq!(
        editor.text().unwrap().replace('Z', ""),
        format!("{README}{lines}"),
        "the phone's lines are whole and in order"
    );
    project.disconnect();
}

/// Behaviour 18: typing goes on while a change is handed over, so the editor never shows the text
/// that call returned. The other client's change in it stays.
#[test]
fn ak20_typing_on_while_a_change_crosses_keeps_the_others_text() {
    let (host, _core, project) = opened(&[Right::View, Right::Edit]);
    let editor = Arc::clone(&project)
        .open_editor("README.md".to_owned())
        .unwrap();
    host.backend
        .host_edit("README.md", "host", &[insert(0, "X")])
        .unwrap();
    let first = format!("{README}one\n");
    let mut merged = String::new();
    assert!(eventually(|| {
        // Handing over the same text again types nothing; it returns the text with the change.
        merged = editor.type_text(first.clone(), first.clone()).unwrap();
        merged == format!("X{README}")
    }));
    let after = editor.type_text(README.to_owned(), first.clone()).unwrap();
    assert_eq!(after, format!("X{first}"));
    // The editor still shows `first`, with more typed at its end.
    let after = editor
        .type_text(first.clone(), format!("{first}two\n"))
        .unwrap();
    assert_eq!(after, format!("X{first}two\n"));
    assert_eq!(editor.save(false).unwrap(), SaveOutcome::Saved);
    assert_eq!(host.file("README.md"), format!("X{first}two\n"));
    project.disconnect();
}

fn insert(at: usize, text: &str) -> Op {
    Op {
        at,
        delete: 0,
        insert: text.to_owned(),
    }
}

fn eventually(mut f: impl FnMut() -> bool) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::time::Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    false
}

#[test]
fn ak24_without_edit_the_editor_is_read_only() {
    let (host, _core, project) = opened(&[Right::View]);
    let editor = Arc::clone(&project)
        .open_editor("README.md".to_owned())
        .unwrap();
    assert!(editor.is_read_only());
    assert!(matches!(
        editor.set_text("no".to_owned()),
        Err(MobileError::ReadOnly(_))
    ));
    assert!(matches!(editor.save(true), Err(MobileError::ReadOnly(_))));
    assert_eq!(host.file("README.md"), README);
    project.disconnect();
}
