//! The local mode's second slice (`SPEC-0326` v7 AK-47 to AK-51): finding files, find and replace,
//! copying a file and deleting a folder into the local history.

use std::fs;
use std::sync::Arc;

use ferris_idea_mobile::{
    HistoryReason, LocalProject, MAX_FILE_BYTES, MobileError, SaveOutcome, open_local_project,
};
use tempfile::TempDir;

fn phone() -> (TempDir, Arc<LocalProject>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Projects/demo");
    fs::create_dir_all(root.join("src/util")).unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join("README.md"), "# Demo\nHello World\n").unwrap();
    fs::write(root.join("src/main.py"), "print('hello')\nhello()\n").unwrap();
    fs::write(root.join("src/util/maths.py"), "def add(a, b):\n").unwrap();
    fs::write(root.join("src/mainly.txt"), "Hello\n").unwrap();
    fs::write(root.join(".git/main.py"), "hello\n").unwrap();
    let project = open_local_project(
        root.to_string_lossy().into_owned(),
        dir.path().join("State").to_string_lossy().into_owned(),
    )
    .unwrap();
    (dir, project)
}

fn s(v: &str) -> String {
    v.to_owned()
}

fn read(project: &LocalProject, path: &str) -> String {
    project.read_file(s(path)).unwrap().text.unwrap()
}

#[test]
fn ak47_finds_files_by_name() {
    let (_dir, project) = phone();
    let paths = |q: &str| -> Vec<String> {
        let found = project.find_files(s(q));
        assert!(!found.truncated);
        found.files.into_iter().map(|f| f.path).collect()
    };
    assert_eq!(
        paths("MAIN"),
        ["src/main.py", "src/mainly.txt"],
        "case is ignored, .git skipped"
    );
    // Name start, then name part, then path part, then scattered letters in the name, then path.
    assert_eq!(paths("ath"), ["src/util/maths.py"]);
    assert_eq!(paths("py")[..2], [s("src/main.py"), s("src/util/maths.py")]);
    assert_eq!(paths("util"), ["src/util/maths.py"]);
    assert_eq!(paths("mpy"), ["src/main.py", "src/util/maths.py"]);
    assert_eq!(paths("sumh"), ["src/util/maths.py"]);
    assert!(paths("").is_empty());
    assert!(paths("zzz").is_empty());
    #[cfg(unix)]
    {
        let root = std::path::PathBuf::from(project.root());
        std::os::unix::fs::symlink(root.join("src"), root.join("linked")).unwrap();
        assert_eq!(paths("linked"), Vec::<String>::new(), "links are skipped");
    }
}

#[test]
fn ak48_the_editor_finds_and_replaces_as_one_step() {
    let (_dir, project) = phone();
    let editor = project.clone().open_editor(s("src/main.py")).unwrap();
    let found = editor.find(s("HELLO"), false);
    assert_eq!(
        found.iter().map(|m| (m.line, m.column)).collect::<Vec<_>>(),
        [(1, 8), (2, 1)]
    );
    assert!(editor.find(s("HELLO"), true).is_empty());
    assert!(editor.find(s("')\nhello"), false).is_empty());
    assert_eq!(
        editor.replace_all(s("')\nhello"), s("x"), false).unwrap(),
        0
    );

    assert_eq!(editor.replace_all(s("hello"), s("grüß"), true).unwrap(), 2);
    assert_eq!(editor.text(), "print('grüß')\ngrüß()\n");
    assert!(editor.is_modified(), "nothing is saved");
    assert_eq!(read(&project, "src/main.py"), "print('hello')\nhello()\n");
    assert_eq!(editor.find(s("GRÜSS"), false).len(), 0);
    assert_eq!(editor.find(s("GRÜß"), false)[0].length, 4);
    assert_eq!(editor.undo().as_deref(), Some("print('hello')\nhello()\n"));
    assert!(!editor.can_undo(), "the replace was one step");
}

#[test]
fn ak49_replaces_in_chosen_files_into_the_history() {
    let (dir, project) = phone();
    let editor = project.clone().open_editor(s("README.md")).unwrap();
    let outcome = project
        .replace_in_files(
            vec![s("README.md"), s("./src/main.py"), s("src/util/maths.py")],
            s("hello"),
            s("Bye"),
            false,
        )
        .unwrap();
    assert_eq!((outcome.files, outcome.replacements), (2, 3));
    assert_eq!(read(&project, "README.md"), "# Demo\nBye World\n");
    assert_eq!(read(&project, "src/main.py"), "print('Bye')\nBye()\n");
    assert_eq!(read(&project, "src/mainly.txt"), "Hello\n", "not chosen");
    let kept = project.local_history(s("src/main.py"));
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].reason, HistoryReason::Replace);
    assert_eq!(
        project.history_text(kept[0].id).unwrap(),
        "print('hello')\nhello()\n"
    );
    assert!(project.local_history(s("src/util/maths.py")).is_empty());
    assert_eq!(editor.save(false).unwrap(), SaveOutcome::Conflict);

    let root = dir.path().join("Projects/demo");
    fs::write(root.join("zz.bin"), [0xff, 0xfe]).unwrap();
    let refused = project.replace_in_files(
        vec![s("src/mainly.txt"), s("zz.bin")],
        s("hello"),
        s("x"),
        false,
    );
    assert!(matches!(refused, Err(MobileError::NotText(_))));
    assert_eq!(
        read(&project, "src/mainly.txt"),
        "Hello\n",
        "nothing written"
    );
    assert!(
        project
            .replace_in_files(vec![s("../x")], s("a"), s("b"), true)
            .is_err()
    );
}

#[test]
fn ak50_copies_a_file() {
    let (_dir, project) = phone();
    project
        .copy_file(s("src/main.py"), s("src/util/copy.py"))
        .unwrap();
    assert_eq!(
        read(&project, "src/util/copy.py"),
        read(&project, "src/main.py")
    );
    assert!(project.copy_file(s("README.md"), s("src/main.py")).is_err());
    assert_eq!(read(&project, "src/main.py"), "print('hello')\nhello()\n");
    assert!(matches!(
        project.copy_file(s("src"), s("src2")),
        Err(MobileError::NotAFile(_))
    ));
    assert!(project.copy_file(s("README.md"), s("../out.md")).is_err());
}

#[test]
fn ak51_deletes_a_folder_into_the_history() {
    let (dir, project) = phone();
    let root = dir.path().join("Projects/demo");
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path(), root.join("src/util/outside")).unwrap();
    assert!(project.delete_folder(s("")).is_err());
    assert!(project.delete_folder(s("README.md")).is_err());

    project.delete_folder(s("src")).unwrap();
    assert!(!root.join("src").exists());
    assert!(dir.path().join("State").exists(), "a link is not followed");
    let kept = project.local_history(s("src/util/maths.py"));
    assert_eq!(kept[0].reason, HistoryReason::Delete);
    assert_eq!(
        project.history_text(kept[0].id).unwrap(),
        "def add(a, b):\n"
    );
    assert_eq!(project.local_history(s("src/main.py")).len(), 1);

    fs::create_dir_all(root.join("big")).unwrap();
    fs::write(root.join("big/small.txt"), "x").unwrap();
    let f = fs::File::create(root.join("big/huge.bin")).unwrap();
    f.set_len(MAX_FILE_BYTES + 1).unwrap();
    assert!(matches!(
        project.delete_folder(s("big")),
        Err(MobileError::TooLarge { .. })
    ));
    assert!(root.join("big/small.txt").exists(), "nothing deleted");
}
