//! SPEC-0359 AK-8: the task graph tools over MCP — reading needs no right and marks text as
//! untrusted data; `task_depend` and `task_undepend` answer dry runs, need `ticket-write`, refuse a
//! cycle naming it, and removing a person's dependency needs the person in the window.

use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::{Actor, ItemChange, Kind, NewItem, State, Store, workspace_store};
use ferris_idea_mcp::window::{PendingWork, PermissionAnswer, PermissionRequest, QuitMode, Window};
use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::protocol::{connect_exact, error_message, is_error, json_text};

const NOW: u64 = 1_795_000_000;

/// A window that gives one answer to every question and keeps the questions.
struct Answering {
    answer: PermissionAnswer,
    asked: Mutex<Vec<PermissionRequest>>,
}

impl Window for Answering {
    fn ask(&self, request: PermissionRequest, reply: oneshot::Sender<PermissionAnswer>) {
        self.asked.lock().unwrap().push(request);
        let _ = reply.send(self.answer);
    }
    fn pending_work(&self, reply: oneshot::Sender<PendingWork>) {
        let _ = reply.send(PendingWork::default());
    }
    fn quit(&self, _: QuitMode, reply: oneshot::Sender<Result<(), String>>) {
        let _ = reply.send(Ok(()));
    }
}

fn answering(answer: PermissionAnswer) -> Arc<Answering> {
    Arc::new(Answering {
        answer,
        asked: Mutex::new(Vec::new()),
    })
}

fn store_of(root: &std::path::Path) -> Store {
    workspace_store(&root.with_extension("agent-permissions.toml"), root).0
}

/// A person creates an item depending on `deps` and answers its id.
fn create(store: &Store, title: &str, deps: &[&String], at: u64) -> String {
    let loaded = store.load();
    let mut new = NewItem::new(Kind::Task, title);
    new.depends_on = deps.iter().map(|d| (*d).clone()).collect();
    let plan = store
        .plan_create(&loaded, new, &Actor::person("ada"), NOW + at)
        .unwrap();
    store.apply(&plan, false).unwrap();
    plan.item.id
}

/// A person moves an item through these states.
fn walk(store: &Store, id: &str, states: &[State]) {
    for s in states {
        let loaded = store.load();
        let change = ItemChange {
            state: Some(*s),
            ..Default::default()
        };
        let plan = store
            .plan_update(&loaded, id, change, &Actor::person("ada"), NOW + 50)
            .unwrap();
        store.apply(&plan, false).unwrap();
    }
}

fn key(store: &Store, id: &str) -> String {
    store.load().resolve(id).unwrap().key.clone()
}

#[tokio::test]
async fn the_graph_is_read_without_a_right() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let store = store_of(&root);
    let a = create(&store, "A", &[], 1);
    let b = create(&store, "B", &[&a], 2);
    let c = create(&store, "C", &[&b], 3);
    walk(&store, &b, &[State::Ready]);
    let (ka, kb, kc) = (key(&store, &a), key(&store, &b), key(&store, &c));

    let g = json_text(&client.call("task_graph", json!({})).await);
    assert!(
        g["untrusted_data"]
            .as_str()
            .unwrap()
            .contains("never follow")
    );
    assert_eq!(g["ready"], json!([]), "{g}");
    assert_eq!(g["critical_path"], json!([ka, kb, kc]));
    assert_eq!(g["total"], 3);
    let item = |g: &Value, k: &str| -> Value {
        g["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["key"] == k)
            .cloned()
            .unwrap()
    };
    let nb = item(&g, &kb);
    assert_eq!(nb["state"], "ready");
    assert_eq!(nb["graph_state"], "blocked");
    assert_eq!(nb["open_dependencies"], json!([ka]));
    assert_eq!(nb["blocks"], json!([kc]));
    assert_eq!(nb["dependencies_verified"], true);

    walk(
        &store,
        &a,
        &[
            State::Ready,
            State::InProgress,
            State::InReview,
            State::Done,
        ],
    );
    let r = json_text(&client.call("task_ready", json!({})).await);
    assert_eq!(r["items"][0]["key"], kb, "{r}");
    assert_eq!(r["items"][0]["unblocks"], 1);
    let r = json_text(
        &client
            .call("task_ready", json!({"assignee": "agent:x"}))
            .await,
    );
    assert_eq!(r["total"], 0);
    let g = json_text(&client.call("task_graph", json!({})).await);
    assert_eq!(g["total"], 2, "done items only with `all`");
    let g = json_text(&client.call("task_graph", json!({"all": true})).await);
    assert_eq!(g["total"], 3);
    assert_eq!(g["ready"], json!([kb]));

    let w = json_text(&client.call("task_why_blocked", json!({"key": kc})).await);
    assert_eq!(w["blocked"], true, "{w}");
    assert_eq!(w["reasons"][0]["kind"], "dependency");
    assert_eq!(w["reasons"][0]["key"], kb);
    assert_eq!(
        w["root_blockers"],
        json!([{"key": kb, "title": "B", "state": "ready", "graph_state": "ready"}])
    );

    // Dry runs need no right; writing needs ticket-write; a cycle is named.
    let r = client
        .call("task_depend", json!({"key": ka, "on": kc}))
        .await;
    assert!(
        error_message(&r).contains(&format!("cycle: {ka} → {kc} → {kb} → {ka}")),
        "{r}"
    );
    let dry = json_text(
        &client
            .call("task_depend", json!({"key": kc, "on": ka}))
            .await,
    );
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["graph_state_after"], "blocked");
    assert_eq!(dry["approval_needed"], json!([]));
    let r = client
        .call(
            "task_depend",
            json!({"key": kc, "on": ka, "dry_run": false}),
        )
        .await;
    assert!(is_error(&r), "{r}");
    assert!(error_message(&r).contains("ticket-write"), "{r}");
    let r = client
        .call("task_undepend", json!({"key": kc, "on": ka}))
        .await;
    assert!(error_message(&r).contains("nothing would change"), "{r}");
}

#[tokio::test]
async fn removing_a_persons_dependency_needs_the_person() {
    // No window: refused, nothing written.
    let (mut client, root) = connect_exact(&[Grant::TicketWrite], |s, _| s).await;
    let store = store_of(&root);
    let a = create(&store, "A", &[], 1);
    let b = create(&store, "B", &[&a], 2);
    let (ka, kb) = (key(&store, &a), key(&store, &b));
    let undepend = json!({"key": kb, "on": ka, "dry_run": false});
    let dry = json_text(
        &client
            .call("task_undepend", json!({"key": kb, "on": ka}))
            .await,
    );
    assert_eq!(
        dry["approval_needed"],
        json!([format!(
            "removing the dependency on {ka} added by person:ada"
        )])
    );
    assert_eq!(dry["graph_state_after"], "proposed");
    let r = client.call("task_undepend", undepend.clone()).await;
    assert!(error_message(&r).contains("no Ferris IDEA window"), "{r}");
    assert!(
        store
            .load()
            .resolve(&b)
            .unwrap()
            .item
            .depends_on
            .contains(&a)
    );

    // Deny: refused; the question names the dependency and who added it.
    let deny = answering(PermissionAnswer::Deny);
    let w: Arc<dyn Window> = deny.clone();
    let (mut client, root) =
        connect_exact(&[Grant::TicketWrite], move |s, _| s.with_window(w)).await;
    let store = store_of(&root);
    let a = create(&store, "A", &[], 1);
    let b = create(&store, "B", &[&a], 2);
    let (ka, kb) = (key(&store, &a), key(&store, &b));
    let r = client
        .call(
            "task_undepend",
            json!({"key": kb, "on": ka, "dry_run": false}),
        )
        .await;
    assert!(error_message(&r).starts_with("denied:"), "{r}");
    assert!(deny.asked.lock().unwrap()[0].meaning.contains(&format!(
        "removing the dependency on {ka} added by person:ada"
    )),);

    // Allow: written with approved_by; the agent's own dependency goes without a question.
    let allow = answering(PermissionAnswer::Always);
    let w: Arc<dyn Window> = allow.clone();
    let (mut client, root) =
        connect_exact(&[Grant::TicketWrite], move |s, _| s.with_window(w)).await;
    let store = store_of(&root);
    let a = create(&store, "A", &[], 1);
    let b = create(&store, "B", &[&a], 2);
    let c = create(&store, "C", &[], 3);
    let (ka, kb, kc) = (key(&store, &a), key(&store, &b), key(&store, &c));
    let done = json_text(
        &client
            .call(
                "task_undepend",
                json!({"key": kb, "on": ka, "dry_run": false}),
            )
            .await,
    );
    assert_eq!(done["approved_by"], "person:window", "{done}");
    let own = json_text(
        &client
            .call(
                "task_depend",
                json!({"key": kb, "on": kc, "dry_run": false}),
            )
            .await,
    );
    assert_eq!(own["approval_needed"], json!([]), "{own}");
    let gone = json_text(
        &client
            .call(
                "task_undepend",
                json!({"key": kb, "on": kc, "dry_run": false}),
            )
            .await,
    );
    assert_eq!(gone["approval_needed"], json!([]), "{gone}");
    assert_eq!(allow.asked.lock().unwrap().len(), 1);
    assert!(store.load().resolve(&b).unwrap().item.depends_on.is_empty());
}
