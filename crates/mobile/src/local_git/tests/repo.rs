//! AK-88 and AK-92: status, commit, and repositories that would lead elsewhere.

use std::fs;
use std::path::{Path, PathBuf};

use super::host::{World, files, git, text};

fn changes(world: &World, name: &str) -> Vec<(String, String)> {
    let status = world.open(name).unwrap().status().unwrap();
    status
        .files
        .into_iter()
        .inspect(|f| assert_eq!(f.staged, None))
        .map(|f| (f.path, f.unstaged.unwrap()))
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

#[test]
fn ak88_status_and_a_commit_of_the_chosen_files() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    let status = phone.status().unwrap();
    assert_eq!(status.branch.as_deref(), Some("main"));
    assert_eq!((status.ahead, status.behind), (Some(0), Some(0)));
    assert_eq!(status.files, []);
    assert_eq!(status.remote.as_deref(), Some(&*world.server.url("/r.git")));

    fs::write(root.join("README.md"), "# HELLO\n").unwrap();
    fs::remove_file(root.join("src/main.rs")).unwrap();
    fs::write(root.join("src/new ä.rs"), "// new\n").unwrap();
    fs::create_dir_all(root.join("target/debug")).unwrap();
    fs::write(root.join("target/debug/app"), "binary").unwrap();
    fs::write(root.join("src/x.log"), "log").unwrap();
    // A repository of its own and a link are not the project's.
    fs::create_dir_all(root.join("other/.git")).unwrap();
    fs::write(root.join("other/file"), "x").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/passwd", root.join("link")).unwrap();
    let all = [
        ("README.md", "modified"),
        ("src/main.rs", "deleted"),
        ("src/new ä.rs", "added"),
    ];
    assert_eq!(changes(&world, "p"), pairs(&all));

    let commit = |message: &str, paths: &[&str], name: &str, email: &str| {
        phone.commit(
            message.to_owned(),
            paths.iter().map(|p| (*p).to_owned()).collect(),
            name.to_owned(),
            email.to_owned(),
        )
    };
    let id = commit(
        " two files\n\nand why \n",
        &["src/main.rs", "src/new ä.rs"],
        "Ann Phone",
        "ann@example.com",
    )
    .unwrap();
    assert_eq!(changes(&world, "p"), pairs(&all[..1]));
    let status = phone.status().unwrap();
    assert_eq!((status.ahead, status.behind), (Some(1), Some(0)));
    assert_eq!(status.commit.as_deref(), Some(id.as_str()));
    // A desktop's Git reads the same.
    assert!(git(&root, &["rev-parse", "HEAD"]).starts_with(&id));
    assert_eq!(
        git(&root, &["log", "-1", "--format=%an|%ae|%cn|%B"]),
        "Ann Phone|ann@example.com|Ann Phone|two files\n\nand why"
    );
    assert_eq!(
        git(
            &root,
            &[
                "-c",
                "core.quotepath=off",
                "show",
                "--name-status",
                "--format="
            ]
        ),
        "D\tsrc/main.rs\nA\tsrc/new ä.rs"
    );
    git(&root, &["fsck", "--strict"]);
    assert_eq!(git(&root, &["diff", "--cached", "--name-only"]), "");
    assert_eq!(git(&root, &["diff", "--name-only"]), "README.md");

    for (message, paths, name, email) in [
        ("  ", &["README.md"][..], "A", "a@b"),
        ("m", &["README.md"], "", "a@b"),
        ("m", &["README.md"], "A", "a@b>"),
        ("m", &["README.md"], "A\nB", "a@b"),
        ("m", &[], "A", "a@b"),
        ("m", &["src/deep/er/x.txt"], "A", "a@b"),
        ("m", &["gone"], "A", "a@b"),
        ("m", &["src"], "A", "a@b"),
        ("m", &[".git/config"], "A", "a@b"),
        ("m", &["../desk/README.md"], "A", "a@b"),
        ("m", &["link"], "A", "a@b"),
    ] {
        assert!(commit(message, paths, name, email).is_err(), "{paths:?}");
    }
    assert!(git(&root, &["rev-parse", "HEAD"]).starts_with(&id));
}

#[test]
fn ak92_the_projects_files_leave_gits_own_alone() {
    let world = World::new();
    world.phone("p");
    let project = world.project("p");
    let listed = project.list(String::new()).unwrap();
    assert!(listed.iter().all(|e| e.name != ".git"));
    assert!(listed.iter().any(|e| e.name == ".gitignore"));
    for path in [
        ".git/config",
        ".GIT/config",
        "src/../.git/config",
        "git~1/config",
    ] {
        assert!(project.read_file(path.to_owned()).is_err(), "{path}");
        assert!(
            project.create_file(path.to_owned() + "2").is_err(),
            "{path}"
        );
        assert!(project.delete(path.to_owned()).is_err(), "{path}");
        let moved = project.rename("README.md".to_owned(), path.to_owned() + "2");
        assert!(moved.is_err(), "{path}");
    }
    project.read_file(".gitignore".to_owned()).unwrap();
}

#[test]
fn ak88_a_change_that_leaves_size_and_time_alone_is_seen() {
    let world = World::new();
    let phone = world.phone("p");
    let file = world.root("p").join("README.md");
    let then = fs::metadata(&file).unwrap().modified().unwrap();
    fs::write(&file, "# jello\n").unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(then)
        .unwrap();
    assert_eq!(phone.status().unwrap().files.len(), 1);
}

#[test]
fn ak88_a_file_that_became_a_folder_is_committed_as_a_whole() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    fs::remove_file(root.join("README.md")).unwrap();
    fs::create_dir(root.join("README.md")).unwrap();
    fs::write(root.join("README.md/part"), "p").unwrap();
    let commit = |paths: &[&str]| {
        let paths = paths.iter().map(|p| (*p).to_owned()).collect();
        phone.commit("m".to_owned(), paths, "A".to_owned(), "a@b".to_owned())
    };
    assert!(text(commit(&["README.md/part"]).unwrap_err()).contains("choose all"));
    commit(&["README.md/part", "README.md"]).unwrap();
    git(&root, &["fsck", "--strict"]);
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
}

#[test]
fn ak88_a_detached_head_and_an_unfinished_merge_are_refused() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    fs::write(root.join("README.md"), "changed\n").unwrap();
    let commit = || {
        let paths = vec!["README.md".to_owned()];
        phone.commit("m".to_owned(), paths, "A".to_owned(), "a@b".to_owned())
    };
    fs::write(root.join(".git/MERGE_HEAD"), "").unwrap();
    assert!(text(commit().unwrap_err()).contains("finish it there"));
    fs::remove_file(root.join(".git/MERGE_HEAD")).unwrap();
    git(&root, &["checkout", "-q", "--detach"]);
    assert_eq!(phone.status().unwrap().branch, None);
    assert!(text(commit().unwrap_err()).contains("not on a branch"));
}

/// Everything a repository's configuration could start or lead elsewhere; the returned file is
/// there once a program ran.
pub fn traps(world: &World, root: &Path) -> PathBuf {
    let mark = world.base.path().join("started");
    let program = world.base.path().join("program");
    fs::write(
        &program,
        format!("#!/bin/sh\necho x >> '{}'\ncat\n", mark.display()),
    )
    .unwrap();
    let run = program.to_str().unwrap();
    let hooks = root.join(".git/hooks");
    fs::create_dir_all(&hooks).unwrap();
    for hook in [
        "pre-commit",
        "prepare-commit-msg",
        "commit-msg",
        "post-commit",
        "pre-push",
        "post-checkout",
        "post-merge",
        "reference-transaction",
        "post-index-change",
    ] {
        fs::copy(&program, hooks.join(hook)).unwrap();
        executable(&hooks.join(hook));
    }
    executable(&program);
    fs::write(root.join(".gitattributes"), "* filter=evil diff=evil\n").unwrap();
    for (key, value) in [
        ("filter.evil.clean", run),
        ("filter.evil.smudge", run),
        ("filter.evil.process", run),
        ("filter.evil.required", "true"),
        ("diff.evil.textconv", run),
        ("core.fsmonitor", run),
        ("core.sshCommand", run),
        ("core.askPass", run),
        ("core.pager", run),
        ("credential.helper", run),
        ("commit.gpgsign", "true"),
        ("push.gpgSign", "true"),
        ("gpg.program", run),
        ("remote.origin.uploadpack", run),
        ("remote.origin.receivepack", run),
        ("remote.origin.pushurl", "https://localhost:1/away"),
        ("url.https://localhost:1/.insteadOf", "https://localhost"),
        ("http.proxy", "http://localhost:1"),
        ("http.sslVerify", "false"),
    ] {
        git(root, &["config", key, value]);
    }
    let _ = fs::remove_file(&mark);
    mark
}

#[test]
fn ak92_a_repositorys_configuration_starts_nothing() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    let mark = traps(&world, &root);
    fs::write(root.join("README.md"), "from the phone\n").unwrap();
    assert_eq!(phone.status().unwrap().files.len(), 2);
    let paths = vec!["README.md".to_owned(), ".gitattributes".to_owned()];
    phone
        .commit("m".to_owned(), paths, "A".to_owned(), "a@b".to_owned())
        .unwrap();
    assert!(!mark.exists(), "a program was started");
    assert_eq!(git(&root, &["show", "HEAD:README.md"]), "from the phone");
}

#[cfg(unix)]
pub fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(not(unix))]
pub fn executable(_: &Path) {}

#[cfg(unix)]
#[test]
fn ak92_a_repository_that_leads_elsewhere_is_refused() {
    use std::os::unix::fs::symlink;
    let world = World::new();
    let other = world.base.path().join("elsewhere");
    fs::create_dir(&other).unwrap();
    fs::write(other.join("keep"), "x").unwrap();
    let dot = |name: &str| world.root(name).join(".git");
    let config = |name: &str, line: &str| {
        let file = dot(name).join("config");
        let old = fs::read_to_string(&file).unwrap();
        fs::write(file, old + line).unwrap();
    };
    let elsewhere = other.display().to_string();
    type Break<'a> = Box<dyn Fn(&str) + 'a>;
    let cases: Vec<(&str, Break)> = vec![
        (
            "worktree",
            Box::new(|n| config(n, &format!("[core]\n\tworktree = {elsewhere}\n"))),
        ),
        ("bare", Box::new(|n| config(n, "[core]\n\tbare = true\n"))),
        (
            "extension",
            Box::new(|n| config(n, "[extensions]\n\tworktreeConfig = true\n")),
        ),
        (
            "alternates",
            Box::new(|n| {
                fs::write(dot(n).join("objects/info/alternates"), &elsewhere).unwrap();
            }),
        ),
        (
            "commondir",
            Box::new(|n| fs::write(dot(n).join("commondir"), &elsewhere).unwrap()),
        ),
        (
            "shallow",
            Box::new(|n| fs::write(dot(n).join("shallow"), "").unwrap()),
        ),
        (
            "file",
            Box::new(|n| {
                fs::rename(dot(n), world.base.path().join("moved")).unwrap();
                let to = world.base.path().join("moved");
                fs::write(dot(n), format!("gitdir: {}\n", to.display())).unwrap();
            }),
        ),
        (
            "link",
            Box::new(|n| {
                let to = world.base.path().join("linked");
                fs::rename(dot(n), &to).unwrap();
                symlink(to, dot(n)).unwrap();
            }),
        ),
        (
            "objects",
            Box::new(|n| {
                let to = world.base.path().join("objects");
                fs::rename(dot(n).join("objects"), &to).unwrap();
                symlink(to, dot(n).join("objects")).unwrap();
            }),
        ),
    ];
    for (name, change) in cases {
        let phone = world.phone(name);
        change(name);
        assert!(world.open(name).is_err(), "{name}");
        // Also when it changes while the project is open.
        assert!(phone.status().is_err(), "{name}");
    }
    assert_eq!(files(&other), [("keep".to_owned(), b"x".to_vec())]);
    fs::create_dir(world.root("plain")).unwrap();
    let Err(e) = world.open("plain") else {
        panic!("a folder without a repository was opened");
    };
    assert!(text(e).contains("no Git repository"));
}
