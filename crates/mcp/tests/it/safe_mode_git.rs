//! `SPEC-0278` AK-10: in safe mode no tool that uses Git starts a program the repository names;
//! what needs the `git` executable is refused with the way to trust the project, and a trusted
//! project's programs run as before. The test runs itself again in a process of its own, because
//! safe mode is switched on for the whole process.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use ferris_idea_core::Grant;
use serde_json::{Value, json};

use super::protocol::{Client, connect_exact};

const CHILD: &str = "FERRIS_IDEA_TEST_SAFE_MODE_GIT";

fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A repository with two branches whose configuration names a program wherever Git takes one; each
/// leaves its name in `ran`.
fn repository(root: &Path, scripts: &Path, ran: &Path) {
    std::fs::create_dir_all(ran).unwrap();
    git(root, &["init", "-q", "-b", "main"]);
    std::fs::write(root.join("a.c"), "int one;\n").unwrap();
    git(root, &["add", "a.c"]);
    git(root, &["commit", "-q", "-m", "first"]);
    git(root, &["branch", "side"]);
    git(root, &["remote", "add", "origin", "ssh://git.invalid/x"]);
    let mark = |what: &str| {
        let file = scripts.join(what);
        let text = format!("#!/bin/sh\n: > '{}'\ncat\n", ran.join(what).display());
        std::fs::write(&file, text).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        file.display().to_string()
    };
    for (key, what) in [
        ("filter.mark.clean", "clean"),
        ("filter.mark.smudge", "smudge"),
        ("diff.mark.textconv", "textconv"),
        ("diff.mark.command", "diff-command"),
        ("diff.external", "diff-external"),
        ("merge.mark.driver", "merge-driver"),
        ("core.fsmonitor", "fsmonitor"),
        ("core.pager", "pager"),
        ("core.sshCommand", "ssh"),
        ("credential.helper", "credential"),
        ("gpg.program", "gpg"),
    ] {
        git(root, &["config", key, &mark(what)]);
    }
    git(root, &["config", "log.showSignature", "true"]);
    for hook in [
        "pre-commit",
        "post-checkout",
        "post-index-change",
        "reference-transaction",
    ] {
        std::fs::copy(mark(hook), root.join(".git/hooks").join(hook)).unwrap();
    }
    std::fs::create_dir_all(root.join(".git/info")).unwrap();
    std::fs::write(
        root.join(".git/info/attributes"),
        "* filter=mark diff=mark merge=mark\n",
    )
    .unwrap();
    // The same size at another time: only the content tells whether the file changed.
    std::fs::write(root.join("a.c"), "int two;\n").unwrap();
}

/// What ran since the last call.
fn taken(ran: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for e in std::fs::read_dir(ran).unwrap().flatten() {
        names.push(e.file_name().to_string_lossy().into_owned());
        let _ = std::fs::remove_file(e.path());
    }
    names.sort();
    names
}

/// The tools, and whether each is answered in safe mode; the others need `git` or change the
/// repository.
fn calls() -> Vec<(&'static str, Value, bool)> {
    vec![
        ("git_status", json!({}), true),
        ("git_repositories", json!({}), true),
        ("git_log", json!({}), true),
        ("git_log", json!({"paths": ["a.c"], "all": true}), true),
        ("git_show", json!({"commit": "HEAD"}), true),
        ("git_show", json!({"commit": "HEAD", "path": "a.c"}), true),
        ("git_diff", json!({"path": "a.c"}), true),
        ("git_blame", json!({"path": "a.c"}), true),
        ("git_line_change", json!({"path": "a.c", "line": 1}), true),
        ("git_branches", json!({}), true),
        ("git_conflicts", json!({}), true),
        ("project_cockpit", json!({}), true),
        ("code_authors", json!({"path": "a.c"}), true),
        ("git_stash", json!({"action": "list"}), false),
        ("git_remotes", json!({}), false),
        ("git_outgoing", json!({}), false),
        ("git_pull", json!({}), false),
        ("git_fetch", json!({}), false),
        ("git_push", json!({"dry_run": false}), false),
        (
            "git_stage",
            json!({"path": "a.c", "action": "stage", "dry_run": false}),
            false,
        ),
        ("git_rebase", json!({"onto": "side"}), false),
        (
            "git_merge",
            json!({"source": "side", "dry_run": false}),
            false,
        ),
        (
            "git_cherry_pick",
            json!({"rev": "side", "dry_run": false}),
            false,
        ),
        (
            "git_switch_branch",
            json!({"name": "side", "dry_run": false}),
            false,
        ),
        ("git_create_branch", json!({"name": "new"}), false),
        ("git_stash", json!({"action": "push"}), false),
        (
            "git_commit",
            json!({"message": "m", "paths": ["a.c"], "dry_run": false}),
            false,
        ),
        (
            "git_rollback",
            json!({"paths": ["a.c"], "dry_run": false}),
            false,
        ),
        ("agent_worktrees", json!({}), false),
        (
            "git_commit_action",
            json!({"commit": "HEAD", "action": "reset", "mode": "mixed", "dry_run": false}),
            false,
        ),
        (
            "git_undo",
            json!({"action": "undo", "dry_run": false}),
            false,
        ),
    ]
}

async fn run(client: &mut Client, ran: &Path) -> Vec<(String, bool, Vec<String>, Value)> {
    let mut out = Vec::new();
    for (tool, args, answered) in calls() {
        let shown = format!("{tool} {args}");
        let said = client.call(tool, args).await;
        out.push((shown, answered, taken(ran), said));
    }
    out
}

#[tokio::test]
async fn safe_mode_starts_no_program_the_repository_names() {
    if std::env::var_os(CHILD).is_none() {
        let name = "safe_mode_git::safe_mode_starts_no_program_the_repository_names";
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture"])
            .env(CHILD, "1")
            .env_remove("FERRIS_IDEA_TRUST_PROJECTS")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            text.contains("1 passed"),
            "{text}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        return;
    }
    let grants = [Grant::VcsWrite, Grant::VcsHistory, Grant::Remote];
    let (mut client, root) = connect_exact(&grants, |s, _| s).await;
    let work = std::env::temp_dir().join(format!("ferris-idea-safe-git-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let ran = work.join("ran");
    repository(
        &root,
        &{
            std::fs::create_dir_all(&work).unwrap();
            work.clone()
        },
        &ran,
    );
    // Something for `git_undo` to take back.
    let made = client
        .call("git_create_branch", json!({"name": "kept"}))
        .await;
    assert!(made.get("error").is_none(), "{made}");
    taken(&ran);

    ferris_idea_core::trust::enforce();
    let safe = run(&mut client, &ran).await;
    let started: Vec<_> = safe
        .iter()
        .filter(|(_, _, ran, _)| !ran.is_empty())
        .map(|(tool, _, ran, _)| format!("{tool}: {ran:?}"))
        .collect();
    assert!(
        started.is_empty(),
        "started in safe mode:\n{}",
        started.join("\n")
    );
    let wrong: Vec<_> = safe
        .iter()
        .filter(|(_, answered, _, said)| {
            let why = said["error"]["message"].as_str().unwrap_or_default();
            let refused = why.contains("Safe mode:") && why.contains("trust_project");
            refused == *answered || (*answered && said.get("error").is_some())
        })
        .map(|(tool, _, _, said)| format!("{tool}: {said}"))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(
        std::fs::read_to_string(root.join("a.c")).unwrap(),
        "int two;\n"
    );

    // Behaviour 5: nothing is installed into the project's environment, with its interpreter.
    let venv = json!({"dry_run": false});
    let said = client.call("python_create_venv", venv).await.to_string();
    assert!(said.contains("Safe mode:"), "{said}");

    // A trusted project loses nothing: its filters run, and nothing is refused for its trust.
    ferris_idea_core::trust::trust_for_process(&root);
    let trusted = run(&mut client, &ran).await;
    assert!(
        trusted[0].2.contains(&"clean".to_owned()),
        "{:?}",
        trusted[0]
    );
    for (tool, _, _, said) in &trusted {
        assert!(!said.to_string().contains("Safe mode:"), "{tool}: {said}");
    }
    let _ = std::fs::remove_dir_all(&work);
}
