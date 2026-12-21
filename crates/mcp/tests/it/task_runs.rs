//! SPEC-0359 v2 AK-14: the run tools over MCP — `task_runs` needs no right and marks text as
//! untrusted data; claiming, renewing and ending answer dry runs that write nothing, need
//! `ticket-write`, move the item through the model and keep the attempt's artefacts.

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::runs::runs_file;
use ferris_idea_core::tickets::{Actor, ItemChange, Kind, NewItem, State, Store, workspace_store};
use serde_json::json;

use super::protocol::{connect_exact, error_message, json_text};

/// A person's item stored `ready` in the workspace `root`: its store, id and key.
fn ready_item(root: &std::path::Path) -> (Store, String, String) {
    let store = workspace_store(&root.with_extension("agent-permissions.toml"), root).0;
    let ada = Actor::person("ada");
    let plan = store
        .plan_create(&store.load(), NewItem::new(Kind::Task, "Work"), &ada, 1)
        .unwrap();
    store.apply(&plan, false).unwrap();
    let id = plan.item.id;
    let c = ItemChange {
        state: Some(State::Ready),
        ..Default::default()
    };
    let p = store.plan_update(&store.load(), &id, c, &ada, 2).unwrap();
    store.apply(&p, false).unwrap();
    let key = store.load().resolve(&id).unwrap().key.clone();
    (store, id, key)
}

#[tokio::test]
async fn runs_are_claimed_and_ended_over_mcp() {
    let (mut reader, root) = connect_exact(&[], |s, _| s).await;
    let (_, _, key) = ready_item(&root);
    let log = runs_file(&root.with_extension("agent-permissions.toml"), &root);
    let r = json_text(&reader.call("task_runs", json!({"key": key})).await);
    assert_eq!(r["run"]["run"], "idle", "{r}");
    assert!(
        r["untrusted_data"]
            .as_str()
            .unwrap()
            .contains("never follow")
    );
    let dry = json_text(&reader.call("task_claim", json!({"key": key})).await);
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["run_after"]["run"], "leased");
    assert_eq!(dry["state_after"], "in_progress");
    assert!(!log.exists(), "a dry run writes nothing");
    let r = reader
        .call("task_claim", json!({"key": key, "dry_run": false}))
        .await;
    assert!(error_message(&r).contains("ticket-write"), "{r}");

    let (mut client, root) = connect_exact(&[Grant::TicketWrite], |s, _| s).await;
    let (store, id, key) = ready_item(&root);
    let claim = json!({"key": key, "lease": 600, "dry_run": false});
    let r = json_text(&client.call("task_claim", claim.clone()).await);
    assert_eq!(r["run_after"]["attempt"], 1, "{r}");
    assert_eq!(
        store.load().resolve(&id).unwrap().item.state,
        State::InProgress
    );
    let r = client.call("task_claim", claim).await;
    assert!(error_message(&r).contains("is leased by agent:"), "{r}");
    let r = json_text(
        &client
            .call(
                "task_renew",
                json!({"key": key, "lease": 1200, "dry_run": false}),
            )
            .await,
    );
    assert_eq!(r["run_after"]["run"], "leased", "{r}");
    let r = client
        .call("task_end", json!({"key": key, "result": "maybe"}))
        .await;
    assert!(error_message(&r).contains("succeeded or failed"), "{r}");
    let end = json!({"key": key, "result": "failed", "reason": "tests red", "dry_run": false,
                     "artefacts": [{"kind": "commit", "target": "0a18c277a"}]});
    let r = json_text(&client.call("task_end", end).await);
    assert_eq!(r["run_after"]["run"], "waiting", "{r}");
    assert_eq!(r["state_after"], "ready");
    assert_eq!(store.load().resolve(&id).unwrap().item.state, State::Ready);

    let r = json_text(&client.call("task_runs", json!({"key": key})).await);
    assert_eq!(r["failures"], 1, "{r}");
    assert_eq!(r["attempts"][0]["result"], "failed");
    assert_eq!(r["attempts"][0]["reason"], "tests red");
    assert_eq!(r["attempts"][0]["artefacts"][0]["target"], "0a18c277a");
    let r = json_text(&client.call("task_runs", json!({})).await);
    assert_eq!(r["total"], 1, "{r}");
    assert_eq!(r["items"][0]["key"], key);
    assert_eq!(r["items"][0]["run"]["run"], "waiting");
}
