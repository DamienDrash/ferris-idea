//! The local mode, Ferris IDEA Lite (`SPEC-0326` v6 AK-41 to AK-46): a project folder on the phone,
//! without any connection.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use ferris_idea_mobile::{
    EntryKind, HISTORY_VERSIONS, HistoryReason, LOCAL_SEARCH_MATCHES, LocalProject, MobileError,
    SaveOutcome, open_local_project,
};
use tempfile::TempDir;

struct Phone {
    _dir: TempDir,
    root: std::path::PathBuf,
    state: std::path::PathBuf,
}

fn phone() -> Phone {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Projects/demo");
    let state = dir.path().join("State/demo");
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("README.md"), "# Demo\nHello world\n").unwrap();
    fs::write(root.join("src/main.py"), "print('hello')\n").unwrap();
    Phone {
        _dir: dir,
        root,
        state,
    }
}

fn open(p: &Phone) -> Arc<LocalProject> {
    open_local_project(
        p.root.to_string_lossy().into_owned(),
        p.state.to_string_lossy().into_owned(),
    )
    .unwrap()
}

fn s(v: &str) -> String {
    v.to_owned()
}

#[test]
fn ak41_lists_and_reads_and_stays_inside_the_project() {
    let p = phone();
    let project = open(&p);
    let names: Vec<_> = project
        .list(s(""))
        .unwrap()
        .into_iter()
        .map(|e| (e.name, e.kind))
        .collect();
    assert_eq!(
        names,
        [
            (s("src"), EntryKind::Directory),
            (s("README.md"), EntryKind::File)
        ]
    );
    assert_eq!(project.list(s("src")).unwrap()[0].path, "src/main.py");
    let file = project.read_file(s("./src/main.py")).unwrap();
    assert_eq!(
        (file.path.as_str(), file.text.as_deref()),
        ("src/main.py", Some("print('hello')\n"))
    );

    fs::write(p.root.join("blob.bin"), [0xff, 0xfe, 0]).unwrap();
    let blob = project.read_file(s("blob.bin")).unwrap();
    assert_eq!((blob.size, blob.text), (3, None));

    for bad in ["../outside", "/etc/hosts", "src/../../x", "a\\b"] {
        assert!(
            matches!(project.read_file(s(bad)), Err(MobileError::Local(_))),
            "{bad}"
        );
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/etc", p.root.join("etc")).unwrap();
        let link = project
            .list(s(""))
            .unwrap()
            .into_iter()
            .find(|e| e.name == "etc")
            .unwrap();
        assert_eq!(link.kind, EntryKind::Link);
        assert!(matches!(
            project.read_file(s("etc/hosts")),
            Err(MobileError::Local(_))
        ));
        assert!(matches!(project.list(s("etc")), Err(MobileError::Local(_))));
    }

    let inside = open_local_project(
        p.root.to_string_lossy().into_owned(),
        p.root.join(".state").to_string_lossy().into_owned(),
    );
    assert!(matches!(inside, Err(MobileError::Local(_))));
}

#[test]
fn ak42_creates_renames_and_deletes_into_the_history() {
    let p = phone();
    let project = open(&p);
    project.create_folder(s("docs")).unwrap();
    project.create_file(s("docs/notes.md")).unwrap();
    assert!(
        project.create_file(s("docs/notes.md")).is_err(),
        "an existing file is refused"
    );
    assert!(
        project.delete(s("docs")).is_err(),
        "a folder with files is not deleted"
    );

    project.rename(s("README.md"), s("docs/README.md")).unwrap();
    assert!(
        project
            .rename(s("src/main.py"), s("docs/README.md"))
            .is_err()
    );
    assert!(!p.root.join("README.md").exists());

    project.delete(s("docs/README.md")).unwrap();
    assert!(!p.root.join("docs/README.md").exists());
    let kept = project.local_history(s("docs/README.md"));
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].reason, HistoryReason::Delete);
    assert_eq!(
        project.history_text(kept[0].id).unwrap(),
        "# Demo\nHello world\n"
    );
    assert!(project.delete(s("")).is_err());
}

#[test]
fn ak43_edits_with_undo_and_saves_with_conflicts() {
    let p = phone();
    let project = open(&p);
    let editor = Arc::clone(&project).open_editor(s("src/main.py")).unwrap();
    assert!(!editor.is_modified() && !editor.can_undo());
    editor.set_text(s("print('one')\n")).unwrap();
    editor.set_text(s("print('two')\n")).unwrap();
    assert!(editor.is_modified());
    assert_eq!(editor.undo().as_deref(), Some("print('one')\n"));
    assert_eq!(editor.redo().as_deref(), Some("print('two')\n"));
    assert_eq!(editor.redo(), None);
    assert_eq!(editor.save(false).unwrap(), SaveOutcome::Saved);
    assert_eq!(
        fs::read_to_string(p.root.join("src/main.py")).unwrap(),
        "print('two')\n"
    );
    assert!(!editor.is_modified());
    let leftovers: Vec<_> = fs::read_dir(p.root.join("src"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(
        leftovers.len(),
        1,
        "no temporary file is left: {leftovers:?}"
    );

    // Another app changes the file: a conflict writes nothing, overwrite writes.
    fs::write(p.root.join("src/main.py"), "print('theirs')\n").unwrap();
    editor.set_text(s("print('mine')\n")).unwrap();
    assert_eq!(editor.save(false).unwrap(), SaveOutcome::Conflict);
    assert_eq!(
        fs::read_to_string(p.root.join("src/main.py")).unwrap(),
        "print('theirs')\n"
    );
    assert_eq!(editor.reload().unwrap(), "print('theirs')\n");
    assert_eq!(
        editor.undo().as_deref(),
        Some("print('mine')\n"),
        "a reload is undoable"
    );
    assert_eq!(
        editor.save(false).unwrap(),
        SaveOutcome::Saved,
        "reloaded, so no conflict"
    );
    fs::remove_file(p.root.join("src/main.py")).unwrap();
    assert_eq!(
        editor.save(false).unwrap(),
        SaveOutcome::Conflict,
        "deleted meanwhile"
    );
    assert_eq!(editor.save(true).unwrap(), SaveOutcome::Saved);
    assert_eq!(
        fs::read_to_string(p.root.join("src/main.py")).unwrap(),
        "print('mine')\n"
    );

    assert!(matches!(
        Arc::clone(&project).open_editor(s("src")),
        Err(MobileError::NotAFile(_))
    ));
    fs::write(p.root.join("blob.bin"), [0xff, 0xfe]).unwrap();
    assert!(matches!(
        Arc::clone(&project).open_editor(s("blob.bin")),
        Err(MobileError::NotText(_))
    ));
}

#[test]
fn ak44_the_local_history_keeps_restores_and_limits() {
    let p = phone();
    let project = open(&p);
    let editor = Arc::clone(&project).open_editor(s("README.md")).unwrap();
    editor.set_text(s("v1\n")).unwrap();
    editor.save(false).unwrap();
    editor.save(false).unwrap();
    let kept = project.local_history(s("README.md"));
    assert_eq!(kept.len(), 1, "an unchanged save keeps nothing more");
    assert_eq!(kept[0].reason, HistoryReason::Save);
    assert_eq!(editor.restore(kept[0].id).unwrap(), "# Demo\nHello world\n");
    assert!(editor.is_modified(), "a restore is not saved by itself");
    assert_eq!(
        editor.undo().as_deref(),
        Some("v1\n"),
        "a restore is undoable"
    );

    let other = Arc::clone(&project).open_editor(s("src/main.py")).unwrap();
    assert!(
        other.restore(kept[0].id).is_err(),
        "only the file's own versions"
    );

    for i in 0..HISTORY_VERSIONS + 5 {
        editor.set_text(format!("v{}\n", i + 2)).unwrap();
        editor.save(false).unwrap();
    }
    let kept = project.local_history(s("README.md"));
    assert_eq!(kept.len(), HISTORY_VERSIONS);
    assert_eq!(
        project.history_text(kept[0].id).unwrap(),
        format!("v{}\n", HISTORY_VERSIONS + 5)
    );

    // The history survives the app, follows a rename and lies outside the project.
    project.rename(s("README.md"), s("INTRO.md")).unwrap();
    drop((editor, other, project));
    let again = open(&p);
    assert_eq!(again.local_history(s("INTRO.md")).len(), HISTORY_VERSIONS);
    assert!(again.local_history(s("README.md")).is_empty());
    assert!(
        again.search(s("v1"), true).files.is_empty(),
        "the history is not in the project"
    );
    assert!(p.state.join("history/index.json").is_file());
}

#[test]
fn ak45_searches_saved_text_files() {
    let p = phone();
    fs::create_dir_all(p.root.join(".git")).unwrap();
    fs::write(p.root.join(".git/config"), "hello git\n").unwrap();
    fs::write(p.root.join("blob.bin"), [0xff, b'h', b'e']).unwrap();
    fs::write(p.root.join("src/größe.txt"), "Größe HELLO hello\n").unwrap();
    let project = open(&p);

    let found = project.search(s("hello"), false);
    let paths: Vec<_> = found.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["README.md", "src/größe.txt", "src/main.py"]);
    assert_eq!(found.total, 4);
    let m = &found.files[1].matches[0];
    assert_eq!(
        (m.line, m.column, m.length),
        (1, 7, 5),
        "columns count characters"
    );
    assert!(found.not_searched.unwrap().contains("1 files"));
    assert!(!found.truncated);

    let exact = project.search(s("hello"), true);
    assert_eq!(exact.total, 2);
    assert_eq!(project.search(s("größe"), false).total, 1);
    assert_eq!(project.search(String::new(), false).total, 0);

    let many = "x\n".repeat(LOCAL_SEARCH_MATCHES as usize + 10);
    fs::write(p.root.join("many.txt"), many).unwrap();
    let cut = project.search(s("x"), true);
    assert_eq!(cut.total, LOCAL_SEARCH_MATCHES);
    assert!(cut.truncated);
}

#[test]
fn ak46_a_damaged_history_is_reported_and_kept() {
    let p = phone();
    drop(open(&p));
    let index = p.state.join("history/index.json");
    fs::write(&index, "{ broken").unwrap();
    let opened = open_local_project(
        p.root.to_string_lossy().into_owned(),
        p.state.to_string_lossy().into_owned(),
    );
    assert!(matches!(opened, Err(MobileError::Local(m)) if m.contains("damaged")));
    assert_eq!(fs::read_to_string(&index).unwrap(), "{ broken");
    assert!(Path::new(&index).is_file());
}
