//! The phone's local projects (`SPEC-0326` v8 AK-52): named, created and opened by the core, never
//! outside the app's folders.

use std::fs;
use std::path::Path;

use ferris_idea_mobile::{
    MobileError, create_local_project, local_project_name_problem, local_projects,
    open_named_local_project,
};

fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[test]
fn ak52_names_that_cannot_name_a_project_are_refused() {
    for good in ["demo", "My notes", "web-site_2", "Ünïcødé"] {
        assert_eq!(local_project_name_problem(good.into()), None, "{good}");
    }
    let long = "x".repeat(101);
    for bad in [
        "",
        "  ",
        ".",
        "..",
        ".hidden",
        "a/b",
        "a\\b",
        "a:b",
        "tab\there",
        " lead",
        "trail ",
        &long,
    ] {
        assert!(
            local_project_name_problem(bad.into()).is_some(),
            "{bad:?} must be refused"
        );
    }
    assert_eq!(local_project_name_problem("x".repeat(100)), None);
}

#[test]
fn ak52_projects_are_created_listed_and_opened_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let (projects, states) = (dir.path().join("Projects"), dir.path().join("History"));
    assert_eq!(
        local_projects(text(&projects)).unwrap(),
        Vec::<String>::new()
    );

    create_local_project(text(&projects), "beta".into()).unwrap();
    create_local_project(text(&projects), "Alpha".into()).unwrap();
    let again = create_local_project(text(&projects), "beta".into()).unwrap_err();
    assert!(
        matches!(again, MobileError::Local(ref m) if m.contains("exists")),
        "{again:?}"
    );
    for bad in ["..", "../escape", "a/b", ".hidden"] {
        assert!(
            create_local_project(text(&projects), bad.into()).is_err(),
            "{bad}"
        );
    }
    assert!(!dir.path().join("escape").exists());

    // A file, a link and a hidden folder are no projects.
    fs::write(projects.join("notes.txt"), "x").unwrap();
    fs::create_dir(projects.join(".cache")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path(), projects.join("link")).unwrap();
    assert_eq!(local_projects(text(&projects)).unwrap(), ["Alpha", "beta"]);

    let project = open_named_local_project(text(&projects), text(&states), "Alpha".into()).unwrap();
    project.create_file("a.txt".into()).unwrap();
    assert!(projects.join("Alpha/a.txt").is_file());
    assert!(
        states.join("Alpha").is_dir(),
        "the history lies beside, not in, the project"
    );
    assert!(!projects.join("Alpha/history").exists());
}

#[test]
fn ak52_only_project_folders_open() {
    let dir = tempfile::tempdir().unwrap();
    let (projects, states) = (dir.path().join("Projects"), dir.path().join("History"));
    create_local_project(text(&projects), "demo".into()).unwrap();
    fs::write(projects.join("file"), "x").unwrap();
    let open = |name: &str| open_named_local_project(text(&projects), text(&states), name.into());
    assert!(open("missing").is_err());
    assert!(open("file").is_err());
    assert!(open("..").is_err());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(projects.join("demo"), projects.join("alias")).unwrap();
        assert!(
            open("alias").is_err(),
            "a link in place of a project is refused"
        );
    }
    assert!(open("demo").is_ok());
}
