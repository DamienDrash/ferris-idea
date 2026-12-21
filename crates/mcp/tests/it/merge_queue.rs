//! SPEC-0381 AK-4: the merge queue over MCP — dry runs by default, rights for the real calls, a
//! test of the merged state, an approval by another identity, landing as an applied change set
//! that never overwrites uncommitted work, and a rollback that refuses once a file changed again.

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_mcp::IdeServer;
use serde_json::{Value, json};

use super::protocol::{attach, connect_custom, connect_exact, error_message, is_error, json_text};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The workspace as a repository: `main` added `main.txt` after `agent/w` left it, the branch
/// changed `a.txt`; the workspace's gate passes only on the merged state.
fn repository(root: &Path) {
    git(root, &["init", "-q", "-b", "main"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    git(root, &["add", "a.txt"]);
    git(root, &["commit", "-q", "-m", "base"]);
    git(root, &["branch", "agent/w"]);
    git(root, &["switch", "-q", "agent/w"]);
    std::fs::write(root.join("a.txt"), "one\nagent\n").unwrap();
    git(root, &["commit", "-q", "-am", "agent"]);
    git(root, &["switch", "-q", "main"]);
    std::fs::write(root.join("main.txt"), "main\n").unwrap();
    git(root, &["add", "main.txt"]);
    git(root, &["commit", "-q", "-m", "main"]);
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(
        root.join(".ferris-idea/check-gates.toml"),
        "defaults = false\n\n[[gate]]\nname = \"merged\"\nkind = \"build\"\ncommand = [\"sh\", \"-c\", \"test -f main.txt && grep -q agent a.txt\"]\n",
    )
    .unwrap();
}

async fn call(client: &mut super::protocol::Client, tool: &str, args: Value) -> Value {
    json_text(&client.call(tool, args).await)
}

#[tokio::test]
async fn the_merge_queue_tests_reviews_lands_and_rolls_back() {
    // Without rights the real calls are refused, naming the right.
    let (mut none, _) = connect_exact(&[], |s, _| s).await;
    for (tool, args) in [
        ("merge_queue_add", json!({"name": "w", "dry_run": false})),
        ("merge_queue_test", json!({"id": "mq-1", "dry_run": false})),
        (
            "merge_queue_review",
            json!({"id": "mq-1", "verdict": "approve", "dry_run": false}),
        ),
        ("merge_queue_land", json!({"id": "mq-1", "dry_run": false})),
    ] {
        let r = none.call(tool, args).await;
        assert!(error_message(&r).starts_with("not granted:"), "{tool}: {r}");
    }

    let slot: Arc<Mutex<Option<IdeServer>>> = Arc::default();
    let keep = slot.clone();
    let (mut a, root) = connect_custom(&[Grant::Run], move |s, _| {
        *keep.lock().unwrap() = Some(s.clone());
        s
    })
    .await;
    let server = slot.lock().unwrap().take().unwrap();
    let mut b = attach(server, "Reviewer").await;
    repository(&root);

    let dry = call(
        &mut a,
        "merge_queue_add",
        json!({"name": "w", "task": "T-7"}),
    )
    .await;
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert!(!root.join(".ferris-idea/merge-queue.json").exists());
    let added = call(
        &mut a,
        "merge_queue_add",
        json!({"name": "w", "task": "T-7", "dry_run": false}),
    )
    .await;
    assert_eq!(added["added"]["id"], "mq-1", "{added}");
    assert_eq!(added["added"]["state"], "queued");
    let again = a
        .call("merge_queue_add", json!({"name": "w", "dry_run": false}))
        .await;
    assert!(error_message(&again).contains("already"), "{again}");

    let dry = call(&mut a, "merge_queue_test", json!({"id": "mq-1"})).await;
    assert_eq!(dry["changed"], json!(["a.txt"]), "{dry}");
    assert_eq!(dry["sandboxed"], true, "{dry}");
    // The gates run in the sandbox (SPEC-0381 v2 behaviour 4a); where it cannot be applied the
    // test is refused and nothing runs.
    let hostable = super::agent_host::hostable();
    let tested = call(
        &mut a,
        "merge_queue_test",
        json!({"id": "mq-1", "dry_run": false}),
    )
    .await;
    if !hostable {
        assert_eq!(tested["entry"]["state"], "failed", "{tested}");
        assert!(
            tested["entry"]["reason"]
                .as_str()
                .unwrap()
                .starts_with("not tested:"),
            "{tested}"
        );
        return;
    }
    assert_eq!(tested["entry"]["state"], "tested", "{tested}");
    assert_eq!(tested["entry"]["test"]["sandboxed"], true, "{tested}");
    assert_eq!(
        tested["entry"]["blocked_by"],
        json!(["no approval by another identity of the tested commit"])
    );

    let own = a
        .call(
            "merge_queue_review",
            json!({"id": "mq-1", "verdict": "approve", "dry_run": false}),
        )
        .await;
    assert!(error_message(&own).contains("cannot approve"), "{own}");
    let land = a
        .call("merge_queue_land", json!({"id": "mq-1", "dry_run": false}))
        .await;
    assert!(error_message(&land).contains("no approval"), "{land}");
    let ok = call(
        &mut b,
        "merge_queue_review",
        json!({"id": "mq-1", "verdict": "approve", "note": "fine", "dry_run": false}),
    )
    .await;
    assert_eq!(ok["entry"]["blocked_by"], json!([]), "{ok}");

    // Uncommitted work in a merged file refuses the landing; nothing is written.
    std::fs::write(root.join("a.txt"), "one\nmine\n").unwrap();
    let refused = a
        .call("merge_queue_land", json!({"id": "mq-1", "dry_run": false}))
        .await;
    assert!(
        is_error(&refused) && error_message(&refused).contains("conflict"),
        "{refused}"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("a.txt")).unwrap(),
        "one\nmine\n"
    );
    std::fs::write(root.join("a.txt"), "one\n").unwrap();

    let dry = call(&mut a, "merge_queue_land", json!({"id": "mq-1"})).await;
    assert_eq!(dry["files"][0]["path"], "a.txt", "{dry}");
    let landed = call(
        &mut a,
        "merge_queue_land",
        json!({"id": "mq-1", "dry_run": false}),
    )
    .await;
    assert_eq!(landed["entry"]["state"], "landed", "{landed}");
    assert_eq!(
        std::fs::read_to_string(root.join("a.txt")).unwrap(),
        "one\nagent\n"
    );
    let set = landed["change_set"].as_str().unwrap().to_owned();
    let status = call(&mut a, "change_set_status", json!({"id": set})).await;
    assert!(status.to_string().contains("applied"), "{status}");

    // A file changed since the landing refuses the rollback; once it holds the landed text again
    // the rollback restores HEAD's text.
    std::fs::write(root.join("a.txt"), "one\nagent\nlater\n").unwrap();
    let refused = a
        .call(
            "merge_queue_rollback",
            json!({"id": "mq-1", "dry_run": false}),
        )
        .await;
    assert!(error_message(&refused).contains("conflict"), "{refused}");
    assert_eq!(
        std::fs::read_to_string(root.join("a.txt")).unwrap(),
        "one\nagent\nlater\n"
    );
    std::fs::write(root.join("a.txt"), "one\nagent\n").unwrap();
    let dry = call(&mut a, "merge_queue_rollback", json!({"id": "mq-1"})).await;
    assert_eq!(dry["landed_after"], json!([]), "{dry}");
    let back = call(
        &mut a,
        "merge_queue_rollback",
        json!({"id": "mq-1", "dry_run": false}),
    )
    .await;
    assert_eq!(back["entry"]["state"], "rolled_back", "{back}");
    assert_eq!(
        std::fs::read_to_string(root.join("a.txt")).unwrap(),
        "one\n"
    );

    let listed = call(&mut a, "merge_queue", json!({})).await;
    assert_eq!(listed["entries"][0]["state"], "rolled_back", "{listed}");
    assert_eq!(
        listed["entries"][0]["reviews"][0]["by"], "mcp:reviewer",
        "{listed}"
    );
    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    for tool in [
        "merge_queue_add",
        "merge_queue_test",
        "merge_queue_review",
        "merge_queue_land",
        "merge_queue_rollback",
    ] {
        assert!(
            log.contains(&format!("\"tool\":\"{tool}\"")),
            "{tool}: {log}"
        );
    }
    assert!(!log.contains("fine"), "the note stays out of the log");
}
