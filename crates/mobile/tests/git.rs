//! Branches, fetch, pull and push from the phone (`SPEC-0326` v5 AK-33 to AK-35). Not on Android:
//! the host functions are not built for it.
#![cfg(all(unix, not(target_os = "android")))]

mod common;

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use common::{Host, HostSetup, core, pair, start_host_with};
use ferris_idea_mobile::{MobileCore, MobileError, RemoteProject};
use ferris_idea_session::Right;

fn host(grant: &[Right]) -> Host {
    start_host_with(HostSetup {
        grant: grant.to_vec(),
        bind: Box::new(|b| {
            ferris_idea_host::bind(
                b,
                ferris_idea_host::HostOptions {
                    language_servers: false,
                    poll: Duration::from_millis(200),
                    ..ferris_idea_host::HostOptions::default()
                },
            );
        }),
        ..HostSetup::default()
    })
}

fn opened(grant: &[Right]) -> (Host, Arc<MobileCore>, Arc<RemoteProject>) {
    let host = host(grant);
    init(&host.project);
    let (_vault, core) = core();
    pair(&core, &host);
    let project = Arc::clone(&core)
        .open_project(host.address(), String::new())
        .unwrap();
    (host, core, project)
}

fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn init(project: &Path) {
    git_in(project, &["init", "-q", "-b", "main"]);
    git_in(project, &["config", "user.name", "Test"]);
    git_in(project, &["config", "user.email", "test@example.invalid"]);
    git_in(project, &["add", "-A"]);
    git_in(project, &["commit", "-q", "-m", "first"]);
}

fn current(project: &RemoteProject) -> String {
    let b = project.git_branches().unwrap();
    b.branches
        .iter()
        .find(|b| b.current)
        .map(|b| b.name.clone())
        .unwrap()
}

#[test]
fn ak33_branches_are_listed_created_switched_and_deleted_without_force() {
    let (host, _core, project) = opened(&[Right::View, Right::Edit, Right::VcsWrite]);
    assert_eq!(current(&project), "main");
    project.create_branch("feature".to_owned()).unwrap();
    assert_eq!(current(&project), "feature");
    // An unmerged commit on the branch.
    std::fs::write(host.project.join("feature.txt"), "f\n").unwrap();
    project
        .commit("on feature".to_owned(), vec!["feature.txt".to_owned()])
        .unwrap();
    project.checkout("main".to_owned()).unwrap();
    assert_eq!(current(&project), "main");
    let names: Vec<String> = project
        .git_branches()
        .unwrap()
        .branches
        .into_iter()
        .map(|b| b.name)
        .collect();
    assert!(names.contains(&"feature".to_owned()), "{names:?}");
    // Not merged: it stays.
    let refused = project.delete_branch("feature".to_owned());
    assert!(refused.as_ref().map_or(true, |o| !o.ok), "{refused:?}");
    assert!(git_in(&host.project, &["branch", "--list", "feature"]).contains("feature"));
    // A merged one goes.
    project.create_branch("done".to_owned()).unwrap();
    project.checkout("main".to_owned()).unwrap();
    assert!(project.delete_branch("done".to_owned()).unwrap().ok);
    assert!(git_in(&host.project, &["branch", "--list", "done"]).is_empty());
    project.disconnect();
}

#[test]
fn ak34_fetch_pull_and_push_with_the_rights() {
    let (host, _core, project) = opened(&[Right::View, Right::Edit, Right::VcsWrite, Right::Push]);
    let remote = host.dir.path().join("remote.git");
    git_in(
        host.dir.path(),
        &["init", "-q", "--bare", "-b", "main", "remote.git"],
    );
    let remote_url = remote.display().to_string();
    git_in(&host.project, &["remote", "add", "origin", &remote_url]);
    git_in(&host.project, &["push", "-q", "-u", "origin", "main"]);
    // Push a new branch: it arrives with an upstream.
    project.create_branch("phone".to_owned()).unwrap();
    std::fs::write(host.project.join("phone.txt"), "from the phone\n").unwrap();
    project
        .commit("from the phone".to_owned(), Vec::new())
        .unwrap();
    let pushed = project.push().unwrap();
    assert!(pushed.ok, "{pushed:?}");
    let head = git_in(&host.project, &["rev-parse", "HEAD"]);
    assert_eq!(git_in(&remote, &["rev-parse", "phone"]), head);
    assert_eq!(
        git_in(
            &host.project,
            &["rev-parse", "--abbrev-ref", "phone@{upstream}"]
        ),
        "origin/phone"
    );
    // Someone else pushes to the branch; fetch and pull bring it.
    let other = host.dir.path().join("other");
    git_in(
        host.dir.path(),
        &["clone", "-q", "-b", "phone", &remote_url, "other"],
    );
    std::fs::write(other.join("other.txt"), "from elsewhere\n").unwrap();
    git_in(&other, &["add", "-A"]);
    git_in(&other, &["commit", "-q", "-m", "elsewhere"]);
    git_in(&other, &["push", "-q", "origin", "phone"]);
    assert!(project.fetch().unwrap().ok);
    let names: Vec<String> = project
        .git_branches()
        .unwrap()
        .branches
        .into_iter()
        .filter(|b| b.remote)
        .map(|b| b.name)
        .collect();
    assert!(names.contains(&"origin/phone".to_owned()), "{names:?}");
    let pulled = project.pull(false).unwrap();
    assert!(pulled.ok, "{pulled:?}");
    assert_eq!(host.file("other.txt"), "from elsewhere\n");
    project.disconnect();
}

/// The app says "Done." to an outcome that is `ok` and has no `output`, so the host answers in those
/// words when nothing was pulled, also to an app of an earlier version.
#[test]
fn ak34_a_pull_that_joined_nothing_says_so() {
    let (host, _core, project) = opened(&[Right::View, Right::Edit, Right::VcsWrite, Right::Push]);
    let at = &host.project;
    let there = host.dir.path().join("remote.git").display().to_string();
    git_in(at, &["init", "-q", "--bare", "-b", "main", &there]);
    git_in(at, &["remote", "add", "origin", &there]);
    std::fs::write(at.join("both.txt"), "theirs\n").unwrap();
    git_in(at, &["add", "both.txt"]);
    git_in(at, &["commit", "-q", "-m", "theirs"]);
    git_in(at, &["push", "-q", "-u", "origin", "main"]);
    git_in(at, &["reset", "-q", "--hard", "HEAD~1"]);
    let head = git_in(at, &["rev-parse", "HEAD"]);
    // A file only this computer has is in the way.
    std::fs::write(at.join("both.txt"), "mine\n").unwrap();
    let said = project.pull(false).unwrap();
    assert!(!said.ok, "{said:?}");
    assert_eq!(said.conflicts, ["both.txt"]);
    assert!(said.output.contains("nothing was pulled"), "{said:?}");
    // Both sides committed it.
    git_in(at, &["add", "both.txt"]);
    git_in(at, &["commit", "-q", "-m", "mine"]);
    let mine = git_in(at, &["rev-parse", "HEAD"]);
    assert_ne!(mine, head);
    let said = project.pull(false).unwrap();
    assert!(!said.ok, "{said:?}");
    assert_eq!(said.conflicts, ["both.txt"]);
    assert!(said.output.contains("nothing was pulled"), "{said:?}");
    assert_eq!(git_in(at, &["rev-parse", "HEAD"]), mine);
    // The remote is gone: Git's own reason, for all three.
    std::fs::rename(&there, host.dir.path().join("away.git")).unwrap();
    for said in [project.pull(false), project.fetch(), project.push()] {
        let said = said.unwrap();
        assert!(!said.ok && said.output.contains("remote.git"), "{said:?}");
    }
    project.disconnect();
}

#[test]
fn ak35_without_the_rights_the_host_refuses_and_nothing_changes() {
    // Without `push`.
    let (host, _core, project) = opened(&[Right::View, Right::Edit, Right::VcsWrite]);
    git_in(
        host.dir.path(),
        &["init", "-q", "--bare", "-b", "main", "remote.git"],
    );
    let remote = host.dir.path().join("remote.git");
    git_in(
        &host.project,
        &["remote", "add", "origin", &remote.display().to_string()],
    );
    let e = project.push().err().unwrap();
    assert!(matches!(e, MobileError::NotGranted(_)), "{e}");
    assert!(e.to_string().contains("push"), "{e}");
    assert!(git_in(&remote, &["branch", "--list"]).is_empty());
    project.disconnect();

    // With `view` only.
    let (host, _core, project) = opened(&[Right::View]);
    for e in [
        project.create_branch("x".to_owned()).err(),
        project.checkout("main".to_owned()).err(),
        project.delete_branch("main".to_owned()).err(),
        project.fetch().err(),
        project.pull(false).err(),
        project.push().err(),
    ] {
        let e = e.expect("refused");
        assert!(matches!(e, MobileError::NotGranted(_)), "{e}");
    }
    assert!(git_in(&host.project, &["branch", "--list", "x"]).is_empty());
    assert_eq!(project.git_branches().unwrap().branches.len(), 1);
    project.disconnect();
}
