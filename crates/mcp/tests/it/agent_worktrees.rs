//! SPEC-0340 AK-7 (v2): the agent-worktree tools over MCP — listing and dry runs need no right,
//! making and removing need `vcs-write`, leave lines in the agent log and keep the branch.

use std::path::Path;

use serde_json::json;

use super::protocol::{connect_custom, connect_exact, error_message, is_error, json_text};

/// Makes `root` a repository with one commit; false when Git is not available.
fn repository(root: &Path) -> bool {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
            .args(args)
            .current_dir(root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    if !git(&["init", "-q"]) {
        return false;
    }
    std::fs::write(root.join("main.py"), "print(1)\n").unwrap();
    git(&["add", "main.py"]) && git(&["commit", "-q", "-m", "one"])
}

#[tokio::test]
async fn making_and_removing_need_vcs_write() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    if !repository(&root) {
        eprintln!("git is not available; skipped");
        return;
    }
    let listed = json_text(&client.call("agent_worktrees", json!({})).await);
    let all = listed["worktrees"].as_array().unwrap();
    assert_eq!(all.len(), 1, "{listed}");
    assert_eq!(all[0]["main"], true);
    assert_eq!(all[0]["ours"], false);

    let dry = json_text(
        &client
            .call("agent_worktree_create", json!({"name": "fix-1"}))
            .await,
    );
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["branch"], "agent/fix-1");
    assert!(!root.join(".ferris-idea/worktrees").exists());
    let bad = client
        .call("agent_worktree_create", json!({"name": "../x"}))
        .await;
    assert!(is_error(&bad), "{bad}");
    let refused = client
        .call(
            "agent_worktree_create",
            json!({"name": "fix-1", "dry_run": false}),
        )
        .await;
    assert!(is_error(&refused), "{refused}");
    assert!(error_message(&refused).contains("vcs-write"), "{refused}");
    assert!(!root.join(".ferris-idea/worktrees/fix-1").exists());
}

#[tokio::test]
async fn an_agent_worktree_is_made_listed_and_removed() {
    let (mut client, root) = connect_custom(&[], |s, _| s).await;
    if !repository(&root) {
        eprintln!("git is not available; skipped");
        return;
    }
    let made = json_text(
        &client
            .call(
                "agent_worktree_create",
                json!({"name": "fix-1", "dry_run": false}),
            )
            .await,
    );
    assert_eq!(made["dry_run"], false, "{made}");
    let path = made["path"].as_str().unwrap().to_owned();
    assert!(Path::new(&path).join("main.py").is_file(), "{made}");

    let listed = json_text(&client.call("agent_worktrees", json!({})).await);
    let ours: Vec<_> = listed["worktrees"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["ours"] == true)
        .collect();
    assert_eq!(ours.len(), 1, "{listed}");
    assert_eq!(ours[0]["name"], "fix-1");
    assert_eq!(ours[0]["branch"], "agent/fix-1");
    assert_eq!(ours[0]["workspace"], made["workspace"]);
    assert_eq!(ours[0]["changed"], 0);

    // A changed file keeps it; the main working tree is never removed.
    std::fs::write(Path::new(&path).join("scratch.py"), "x\n").unwrap();
    let kept = client
        .call(
            "agent_worktree_remove",
            json!({"name": "fix-1", "dry_run": false}),
        )
        .await;
    assert!(error_message(&kept).contains("changed"), "{kept}");
    std::fs::remove_file(Path::new(&path).join("scratch.py")).unwrap();
    let dry = json_text(
        &client
            .call("agent_worktree_remove", json!({"name": "fix-1"}))
            .await,
    );
    assert_eq!(dry["would_remove"]["name"], "fix-1", "{dry}");
    assert!(Path::new(&path).exists());
    let removed = json_text(
        &client
            .call(
                "agent_worktree_remove",
                json!({"name": "fix-1", "dry_run": false}),
            )
            .await,
    );
    assert_eq!(removed["branch_kept"], "agent/fix-1", "{removed}");
    assert!(!Path::new(&path).exists());

    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    assert!(log.contains("\"agent_worktree_create\""), "{log}");
    assert!(log.contains("\"agent_worktree_remove\""), "{log}");
}
