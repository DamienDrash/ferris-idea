//! `SPEC-0389` AK-7, AK-18: `git_undo` over MCP — an agent takes back its own newest unpushed work
//! with `vcs-write`, rewrites more only with `vcs-history`, and never undoes somebody else.

use std::path::Path;

use ferris_idea_core::Grant;
use serde_json::{Value, json};

use super::protocol::{Client, connect_exact, error_message, is_error, json_text};

fn git(root: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "git {args:?}: {err}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// A repository with one commit made by a person in Ferris IDEA.
fn repository(root: &Path) {
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.name", "Test Author"]);
    git(root, &["config", "user.email", "test@example.invalid"]);
    std::fs::write(root.join("a.txt"), "1\n").unwrap();
    let repo = ferris_idea_vcs::Repo::discover(root).unwrap();
    repo.commit("by a person", &["a.txt".into()], false)
        .unwrap();
}

async fn commit(client: &mut Client, root: &Path, text: &str) {
    std::fs::write(root.join("a.txt"), text).unwrap();
    let args = json!({"message": format!("agent {text}"), "paths": ["a.txt"], "dry_run": false});
    let done = client.call("git_commit", args).await;
    assert!(!is_error(&done), "{done}");
}

async fn undo(client: &mut Client, action: &str, entry: Option<u64>, dry_run: bool) -> Value {
    let args = json!({"action": action, "entry": entry, "dry_run": dry_run});
    client.call("git_undo", args).await
}

#[tokio::test]
async fn an_agent_undoes_its_own_commit_and_no_one_elses() {
    let (mut client, root) = connect_exact(&[Grant::VcsWrite], |s, _| s).await;
    repository(&root);
    let first = git(&root, &["rev-parse", "HEAD"]);
    let nothing = undo(&mut client, "undo", None, true).await;
    assert!(
        error_message(&nothing).contains("nothing to undo"),
        "{nothing}"
    );
    let person = undo(&mut client, "undo", Some(1), false).await;
    assert!(
        error_message(&person).contains("made by a person"),
        "{person}"
    );

    commit(&mut client, &root, "2\n").await;
    let second = git(&root, &["rev-parse", "HEAD"]);
    let list = json_text(&client.call("git_undo", json!({})).await);
    let rows = list["entries"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{list}");
    assert_eq!(rows[0]["entry"]["action"], "commit");
    assert!(rows[0]["entry"]["who"]["agent"].is_string(), "{list}");
    assert!(rows[0]["entry"]["who"]["session"].is_string(), "{list}");
    assert_eq!(rows[0]["refused"], Value::Null);
    assert!(
        rows[1]["refused"].as_str().unwrap().contains("a person"),
        "{list}"
    );

    // A dry run by default: it names what would move.
    let dry = json_text(&client.call("git_undo", json!({"action": "undo"})).await);
    assert_eq!(
        (&dry["done"], &dry["needs_history"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(dry["refs"][0]["new"], json!(first));
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), second);

    let done = json_text(&undo(&mut client, "undo", None, false).await);
    assert_eq!(done["message"], "agent 2\n", "{done}");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), first);
    assert_eq!(git(&root, &["status", "--porcelain", "a.txt"]), "M  a.txt");
    json_text(&undo(&mut client, "redo", None, false).await);
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), second);

    // Another connection is another session, whatever it calls itself.
    let shared = root.clone();
    let (mut other, other_root) =
        connect_exact(&[Grant::VcsWrite, Grant::VcsHistory], |s, _| s).await;
    repository(&other_root);
    let journal = ".git/ferris-idea/journal.jsonl";
    let mine = std::fs::read_to_string(shared.join(journal)).unwrap();
    std::fs::write(other_root.join(journal), mine).unwrap();
    let refused = undo(&mut other, "undo", Some(2), false).await;
    assert!(
        error_message(&refused).contains("another session"),
        "{refused}"
    );
}

#[tokio::test]
async fn pushed_history_needs_its_own_right() {
    for grants in [
        &[Grant::VcsWrite][..],
        &[Grant::VcsWrite, Grant::VcsHistory][..],
    ] {
        let allowed = grants.len() == 2;
        let (mut client, root) = connect_exact(grants, |s, _| s).await;
        repository(&root);
        commit(&mut client, &root, "2\n").await;
        git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        let pushed = git(&root, &["rev-parse", "HEAD"]);
        let dry = json_text(&undo(&mut client, "undo", None, true).await);
        assert_eq!(dry["pushed_in"], "origin/main", "{dry}");
        assert!(dry["needs_history"].is_string(), "{dry}");
        let done = undo(&mut client, "undo", None, false).await;
        assert_eq!(is_error(&done), !allowed, "{done}");
        assert_eq!(git(&root, &["rev-parse", "HEAD"]) == pushed, !allowed);
        if !allowed {
            assert!(error_message(&done).contains("`vcs-history`"), "{done}");
        }
        // The call is in the agent log, refused or not.
        let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
        let line = log.lines().rfind(|l| l.contains("git_undo")).unwrap();
        assert!(line.contains("vcs-history"), "{line}");
    }
}

/// SPEC-0053 AK-17: what rewrites history needs `vcs-history` beside `vcs-write`; the refusal says
/// which right is missing and where to give it, and moves nothing.
#[tokio::test]
async fn rewriting_tools_need_vcs_history() {
    let calls = [
        ("git_rebase", json!({"onto": "main", "dry_run": false})),
        (
            "git_commit_action",
            json!({"commit": "HEAD~1", "action": "reset"}),
        ),
        (
            "git_commit_action",
            json!({"commit": "HEAD", "action": "undo"}),
        ),
        (
            "git_commit_action",
            json!({"commit": "HEAD", "action": "drop"}),
        ),
        (
            "git_commit_action",
            json!({"commit": "HEAD", "action": "edit-message", "message": "m"}),
        ),
        (
            "git_branch_action",
            json!({"action": "delete", "name": "old", "dry_run": false}),
        ),
        (
            "git_branch_action",
            json!({"action": "checkout_and_rebase", "name": "old", "dry_run": false}),
        ),
    ];
    let (mut client, root) = connect_exact(&[Grant::VcsWrite], |s, _| s).await;
    repository(&root);
    git(&root, &["branch", "old"]);
    git(&root, &["checkout", "-q", "-b", "topic"]);
    commit(&mut client, &root, "2\n").await;
    commit(&mut client, &root, "3\n").await;
    let refs = || git(&root, &["for-each-ref"]) + &git(&root, &["rev-parse", "HEAD"]);
    let before = refs();
    for (tool, args) in &calls {
        let refused = client.call(tool, args.clone()).await;
        let message = error_message(&refused);
        assert!(
            message.starts_with("not granted:"),
            "{tool} {args}: {message}"
        );
        assert!(
            message.contains("`vcs-history` right")
                && message.contains("allow = [\"vcs-history\"]")
                && message.contains("agent-permissions.toml"),
            "{message}"
        );
        assert_eq!(refs(), before, "{tool} {args}");
    }
    // Dry runs stay free, and the rest of `vcs-write` stays with it.
    let dry = client.call("git_rebase", json!({"onto": "main"})).await;
    assert!(!is_error(&dry), "{dry}");
    let rename = json!({"action": "rename", "name": "old", "new_name": "older", "dry_run": false});
    let renamed = client.call("git_branch_action", rename).await;
    assert!(!is_error(&renamed), "{renamed}");
    let revert = json!({"commit": "HEAD", "action": "revert"});
    let reverted = client.call("git_commit_action", revert).await;
    assert!(!is_error(&reverted), "{reverted}");

    // A merge that stopped is finished or given up with `vcs-write`, a rebase is not.
    git(&root, &["checkout", "-q", "main"]);
    commit(&mut client, &root, "other\n").await;
    let merge = json!({"source": "topic", "dry_run": false, "allow_conflicts": true});
    let merge = json_text(&client.call("git_merge", merge).await);
    assert_eq!(merge["in_progress"], "merge", "{merge}");
    let abort = json!({"action": "abort"});
    let aborted = client.call("git_rebase", abort.clone()).await;
    assert!(!is_error(&aborted), "{aborted}");
    let stopped = std::process::Command::new("git")
        .args(["rebase", "topic"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!stopped.status.success());
    for action in ["continue", "skip", "abort"] {
        let refused = client.call("git_rebase", json!({"action": action})).await;
        assert!(
            error_message(&refused).contains("`vcs-history` right"),
            "{action}: {refused}"
        );
    }
    assert!(root.join(".git/rebase-merge").is_dir());

    // `vcs-history` alone gives nothing; with both the operations work.
    let (mut client, root) = connect_exact(&[Grant::VcsHistory], |s, _| s).await;
    repository(&root);
    git(&root, &["branch", "old"]);
    let delete = json!({"action": "delete", "name": "old", "dry_run": false});
    let refused = client.call("git_branch_action", delete.clone()).await;
    assert!(error_message(&refused).contains("`vcs-write` right"));
    let (mut client, root) = connect_exact(&[Grant::VcsWrite, Grant::VcsHistory], |s, _| s).await;
    repository(&root);
    git(&root, &["branch", "old"]);
    let deleted = json_text(&client.call("git_branch_action", delete).await);
    assert_eq!(deleted["ok"], true, "{deleted}");
    assert_eq!(git(&root, &["branch", "--list", "old"]), "");
    // Making the deletion again rewrites, too: its undo is free, its redo is not.
    json_text(&undo(&mut client, "undo", None, false).await);
    let redo = json_text(&undo(&mut client, "redo", None, true).await);
    assert!(redo["needs_history"].is_string(), "{redo}");
    json_text(&undo(&mut client, "redo", None, false).await);
}

/// SPEC-0053 AK-17: a pull that replays or gives up own commits is refused before the network.
#[tokio::test]
async fn a_pull_that_rewrites_needs_vcs_history() {
    let (mut client, root) = connect_exact(&[Grant::VcsWrite, Grant::Remote], |s, _| s).await;
    repository(&root);
    for way in ["rebase", "reset"] {
        let refused = client
            .call("git_pull", json!({way: true, "dry_run": false}))
            .await;
        assert!(
            error_message(&refused).contains("`vcs-history` right"),
            "{refused}"
        );
    }
    let plain = client.call("git_pull", json!({"dry_run": false})).await;
    assert!(!error_message(&plain).contains("not granted"), "{plain}");
}

/// SPEC-0389 AK-6, AK-18: an older entry needs `vcs-history`, a branch that moved is refused.
#[tokio::test]
async fn an_older_entry_and_a_moved_branch_are_refused() {
    let (mut client, root) = connect_exact(&[Grant::VcsWrite], |s, _| s).await;
    repository(&root);
    commit(&mut client, &root, "2\n").await;
    commit(&mut client, &root, "3\n").await;
    let head = git(&root, &["rev-parse", "HEAD"]);
    let older = undo(&mut client, "undo", Some(2), false).await;
    assert!(is_error(&older), "{older}");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), head);
    git(&root, &["commit", "-q", "--allow-empty", "-m", "outside"]);
    let head = git(&root, &["rev-parse", "HEAD"]);
    let moved = undo(&mut client, "undo", None, false).await;
    assert!(is_error(&moved), "{moved}");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), head);
}

#[tokio::test]
async fn a_switch_and_a_branch_are_taken_back_by_their_agent() {
    let (mut client, root) = connect_exact(&[Grant::VcsWrite], |s, _| s).await;
    repository(&root);
    let branch = client
        .call("git_create_branch", json!({"name": "topic"}))
        .await;
    assert!(!is_error(&branch), "{branch}");
    git(&root, &["checkout", "-q", "topic"]);
    commit(&mut client, &root, "2\n").await;
    let switched = client
        .call(
            "git_switch_branch",
            json!({"name": "main", "dry_run": false}),
        )
        .await;
    assert!(!is_error(&switched), "{switched}");
    let done = json_text(&undo(&mut client, "undo", None, false).await);
    assert_eq!(done["files"], json!(["a.txt"]), "{done}");
    assert_eq!(git(&root, &["branch", "--show-current"]), "topic");
    assert_eq!(std::fs::read_to_string(root.join("a.txt")).unwrap(), "2\n");
    let unknown = client.call("git_undo", json!({"action": "reset"})).await;
    assert!(is_error(&unknown));
}

/// SPEC-0053 AK-18: an agent amends its own newest unpushed commit with `vcs-write`; a commit of
/// somebody else, or a pushed one, only with `vcs-history` too.
#[tokio::test]
async fn an_amend_of_a_foreign_or_pushed_commit_needs_the_right_to_rewrite() {
    let (mut client, root) = connect_exact(&[Grant::Write, Grant::VcsWrite], |s, _| s).await;
    repository(&root);
    let amend = json!({"message": "better", "paths": [], "amend": true, "dry_run": false});
    let refused = client.call("git_commit", amend.clone()).await;
    assert!(
        error_message(&refused).contains("`vcs-history` right"),
        "{refused}"
    );
    commit(&mut client, &root, "mine\n").await;
    let done = client.call("git_commit", amend.clone()).await;
    assert!(!is_error(&done), "{done}");
    assert_eq!(git(&root, &["log", "-1", "--format=%s"]).trim(), "better");
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let refused = client.call("git_commit", amend).await;
    assert!(
        error_message(&refused).contains("`vcs-history` right"),
        "{refused}"
    );
}

/// SPEC-0389 behaviour 64: what Git itself carries out for an agent is the agent's own in the
/// journal, so it takes it back itself: a stash with `vcs-write`, a merge not without `vcs-history`.
#[tokio::test]
async fn a_stash_and_a_merge_are_the_agents_own() {
    let (mut client, root) = connect_exact(&[Grant::Write, Grant::VcsWrite], |s, _| s).await;
    repository(&root);
    git(&root, &["checkout", "-q", "-b", "side"]);
    std::fs::write(root.join("side.txt"), "side\n").unwrap();
    git(&root, &["add", "side.txt"]);
    git(&root, &["commit", "-q", "-m", "side"]);
    git(&root, &["checkout", "-q", "main"]);
    std::fs::write(root.join("a.txt"), "local\n").unwrap();
    let pick = json!({"rev": "side", "dry_run": false});
    for (tool, args) in [
        ("git_stash", json!({"action": "push"})),
        ("git_cherry_pick", pick),
        (
            "git_merge",
            json!({"source": "side", "dry_run": false, "allow_conflicts": true}),
        ),
    ] {
        let done = client.call(tool, args).await;
        assert!(!is_error(&done), "{tool}: {done}");
        let repo = ferris_idea_vcs::Repo::discover(&root).unwrap();
        let entry = repo.journal().unwrap().pop().unwrap();
        assert!(entry.who.agent.is_some(), "{tool}: {entry:?}");
        assert_eq!(entry.no_undo, None);
        let undone = undo(&mut client, "undo", Some(entry.id), false).await;
        if tool == "git_stash" {
            assert!(!is_error(&undone), "{undone}");
            let text = std::fs::read_to_string(root.join("a.txt")).unwrap();
            assert_eq!(text, "local\n");
            assert_eq!(git(&root, &["stash", "list"]), "");
            git(&root, &["checkout", "-q", "a.txt"]);
        } else {
            assert!(error_message(&undone).contains("vcs-history"), "{undone}");
        }
    }
}
