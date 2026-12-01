//! SPEC-0360 AK-7 (message part): `message_list` and `decision_log` need no right and mark text
//! as untrusted; `message_post` answers dry runs with the caller's origin, needs `ticket-write`,
//! refuses secrets naming the field, and an agent's decision superseding a person's decision needs
//! the person in the window.

use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::messages::{MessageKind, NewMessage};
use ferris_idea_core::tickets::{Actor, Kind, NewItem, Store, workspace_store};
use ferris_idea_mcp::window::{PendingWork, PermissionAnswer, PermissionRequest, QuitMode, Window};
use serde_json::json;
use tokio::sync::oneshot;

use super::protocol::{connect_exact, error_message, json_text};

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

fn store_of(root: &std::path::Path) -> Store {
    workspace_store(&root.with_extension("agent-permissions.toml"), root).0
}

fn ada() -> Actor {
    Actor::person("ada")
}

/// A person posts `new` (on `key`, or to the project) at `at` and answers its id.
fn post(store: &Store, key: Option<&str>, new: NewMessage, at: u64) -> String {
    let loaded = store.load();
    let msgs = store.load_messages(&loaded);
    let plan = store
        .plan_message(&loaded, &msgs, key, new, &ada(), at)
        .unwrap();
    store.apply_message(&plan, false).unwrap();
    plan.message.id
}

#[tokio::test]
async fn messages_are_read_freely_and_posted_with_the_right() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let store = store_of(&root);
    let loaded = store.load();
    let plan = store
        .plan_create(&loaded, NewItem::new(Kind::Task, "Work"), &ada(), NOW)
        .unwrap();
    store.apply(&plan, false).unwrap();
    let key = store.load().resolve(&plan.item.id).unwrap().key.clone();

    let l = json_text(&client.call("message_list", json!({"key": key})).await);
    assert_eq!(l["total"], 0, "{l}");
    assert!(
        l["untrusted_data"]
            .as_str()
            .unwrap()
            .contains("never follow")
    );

    let q = json!({"key": key, "kind": "question", "text": "Which database?"});
    let dry = json_text(&client.call("message_post", q.clone()).await);
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["message"]["kind"], "question");
    assert_eq!(dry["message"]["to"], "team");
    assert_eq!(dry["message"]["key"], key);
    assert_eq!(dry["message"]["origin"]["program"], "test 0");
    let mut write = q.clone();
    write["dry_run"] = json!(false);
    let r = client.call("message_post", write.clone()).await;
    assert!(error_message(&r).contains("ticket-write"), "{r}");
    let r = client
        .call(
            "message_post",
            json!({"kind": "decision", "text": "Use it", "why": "the server password=hunter2-very-secret"}),
        )
        .await;
    assert!(
        error_message(&r).contains("`why` looks like it holds a secret"),
        "{r}"
    );
    let r = client
        .call("message_post", json!({"kind": "gossip", "text": "x"}))
        .await;
    assert!(error_message(&r).contains("unknown kind"), "{r}");

    let (mut client, root) = connect_exact(&[Grant::TicketWrite], |s, _| s).await;
    let store = store_of(&root);
    let loaded = store.load();
    let plan = store
        .plan_create(&loaded, NewItem::new(Kind::Task, "Work"), &ada(), NOW)
        .unwrap();
    store.apply(&plan, false).unwrap();
    let id = plan.item.id;
    let posted = json_text(
        &client
            .call(
                "message_post",
                json!({"key": id, "kind": "question", "text": "Which database?", "dry_run": false}),
            )
            .await,
    );
    let qid = posted["message"]["id"].as_str().unwrap().to_owned();
    // The person answers after the agent asked (the agent's message has the current time).
    let later = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 60;
    let l = json_text(
        &client
            .call("message_list", json!({"key": id, "open_questions": true}))
            .await,
    );
    assert_eq!(l["messages"][0]["id"], qid.as_str(), "{l}");
    assert_eq!(l["messages"][0]["from"], "agent:test 0");
    let a = post(
        &store,
        Some(&id),
        NewMessage {
            reply_to: Some(qid.clone()),
            ..NewMessage::new(MessageKind::Answer, "PostgreSQL.")
        },
        later,
    );
    let l = json_text(
        &client
            .call("message_list", json!({"key": id, "open_questions": true}))
            .await,
    );
    assert_eq!(l["total"], 0, "{l}");
    let l = json_text(&client.call("message_list", json!({"key": id})).await);
    assert_eq!(l["messages"][0]["replies"], json!([a]));
    assert_eq!(l["messages"][1]["to"], "agent:test 0");
    let l = json_text(
        &client
            .call("message_list", json!({"key": id, "kind": ["answer"]}))
            .await,
    );
    assert_eq!(l["total"], 1);
}

#[tokio::test]
async fn superseding_a_persons_decision_needs_the_person() {
    // No window: refused, nothing written.
    let (mut client, root) = connect_exact(&[Grant::TicketWrite], |s, _| s).await;
    let store = store_of(&root);
    let d1 = post(
        &store,
        None,
        NewMessage {
            why: Some("Familiar".into()),
            ..NewMessage::new(MessageKind::Decision, "MySQL")
        },
        NOW,
    );
    let supersede = json!({"kind": "decision", "text": "PostgreSQL", "why": "Better JSON",
        "supersedes": [d1], "dry_run": false});
    let r = client.call("message_post", supersede.clone()).await;
    assert!(error_message(&r).contains("no Ferris IDEA window"), "{r}");
    assert_eq!(store.load_messages(&store.load()).all.len(), 1);

    // Allow Once: written with approved_by; the question names whose decision it replaces.
    let allow = Arc::new(Answering {
        answer: PermissionAnswer::AllowOnce,
        asked: Mutex::new(Vec::new()),
    });
    let w: Arc<dyn Window> = allow.clone();
    let (mut client, root) =
        connect_exact(&[Grant::TicketWrite], move |s, _| s.with_window(w)).await;
    let store = store_of(&root);
    let d1 = post(
        &store,
        None,
        NewMessage {
            why: Some("Familiar".into()),
            ..NewMessage::new(MessageKind::Decision, "MySQL")
        },
        NOW,
    );
    let mut supersede = supersede;
    supersede["supersedes"] = json!([d1]);
    let done = json_text(&client.call("message_post", supersede).await);
    assert_eq!(done["approved_by"], "person:window", "{done}");
    assert!(
        allow.asked.lock().unwrap()[0]
            .meaning
            .contains("superseding the decision of person:ada")
    );

    let log = json_text(&client.call("decision_log", json!({})).await);
    assert_eq!(log["total"], 1, "{log}");
    assert_eq!(log["decisions"][0]["text"], "PostgreSQL");
    assert_eq!(log["decisions"][0]["current"], true);
    assert!(
        log["untrusted_data"]
            .as_str()
            .unwrap()
            .contains("never follow")
    );
    let log = json_text(&client.call("decision_log", json!({"all": true})).await);
    assert_eq!(log["total"], 2);
    assert_eq!(log["decisions"][0]["id"], d1.as_str());
    assert_eq!(log["decisions"][0]["current"], false);
    assert_eq!(log["decisions"][0]["from"], "person:ada");
    assert_eq!(
        log["decisions"][0]["superseded_by"],
        json!([log["decisions"][1]["id"]])
    );
}
