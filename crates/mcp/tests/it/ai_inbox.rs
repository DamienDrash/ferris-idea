//! SPEC-0363 AK-36 for `ai_inbox` (behaviours 78, 80) and behaviour 79 for `agent_host_start`
//! with `ticket` (SPEC-0352 v5 AK-26): the inbox lists a session that needs the person beside the
//! ticket store's items, `open` only shows, `dismiss` needs `agents` and is refused for Decide now,
//! `restore` brings an item back — against the fake ACP agent of `ferris-idea-core`'s tests.

use ferris_idea_core::Grant;
use ferris_idea_core::agent_host::host_file;
use ferris_idea_core::ai_inbox;
use ferris_idea_core::tickets::messages::{MessageKind, NewMessage, Recipient};
use ferris_idea_core::tickets::{Actor, Kind, NewItem, Store, workspace_store};
use serde_json::{Value, json};

use super::protocol::{connect_exact, error_message, json_text};

const FAKE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../core/tests/fixtures/fake-acp-agent.sh"
);

fn configure_fake(root: &std::path::Path) {
    std::fs::write(
        host_file(&root.with_extension("agent-permissions.toml")),
        format!(
            "[[agent]]\nid = \"fake\"\nname = \"Fake agent\"\ncommand = \"/bin/sh\"\nargs = [\"{FAKE}\"]\n"
        ),
    )
    .unwrap();
}

fn store_of(root: &std::path::Path) -> Store {
    workspace_store(&root.with_extension("agent-permissions.toml"), root).0
}

fn item_ids(list: &Value, group: &str) -> Vec<String> {
    list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g["group"] == group)
        .flat_map(|g| g["items"].as_array().unwrap().iter())
        .map(|i| i["id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn ai_inbox_lists_opens_and_refuses() {
    if !super::agent_host::hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    configure_fake(&root);
    let store = store_of(&root);
    let loaded = store.load();
    let messages = store.load_messages(&loaded);
    let mut ask = NewMessage::new(
        MessageKind::Question,
        "Which parser? sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789",
    );
    ask.to = Some(Recipient::Actor(ai_inbox::person()));
    let plan = store
        .plan_message(
            &loaded,
            &messages,
            None,
            ask,
            &Actor::agent("codex"),
            1_800_000_000,
        )
        .unwrap();
    store.apply_message(&plan, true).unwrap();
    let question = format!("message:{}", plan.message.id);

    // A session that needs the person is in Decide now.
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false}),
            )
            .await,
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    let asked = json_text(
        &client
            .call(
                "agent_host_prompt",
                json!({"id": id, "text": "needs-approval", "wait_seconds": 10}),
            )
            .await,
    );
    assert_eq!(asked["hosted"]["state"], "waiting_for_approval", "{asked}");
    let list = json_text(&client.call("ai_inbox", json!({})).await);
    let session = format!("session:{id}");
    assert_eq!(
        item_ids(&list, "decide_now"),
        std::slice::from_ref(&session),
        "{list}"
    );
    assert_eq!(
        item_ids(&list, "messages_to_you"),
        std::slice::from_ref(&question)
    );
    assert_eq!(list["open"], 2);
    let text = list.to_string();
    assert!(
        !text.contains("abcdefghijklmnopqrstuvwxyz0123456789"),
        "masked: {text}"
    );
    let row = &list["groups"][0]["items"][0];
    assert_eq!(row["dismissable"], false);
    assert!(
        row["sentence"]
            .as_str()
            .unwrap()
            .starts_with("Fake agent is waiting for your approval"),
        "{row}"
    );

    // Decide now cannot be dismissed; an unknown action and a missing id are refused.
    let refused = client
        .call("ai_inbox", json!({"action": "dismiss", "id": session}))
        .await;
    assert!(
        error_message(&refused).contains("cannot be dismissed"),
        "{refused}"
    );
    let bad = client
        .call("ai_inbox", json!({"action": "allow", "id": session}))
        .await;
    assert!(error_message(&bad).contains("unknown action"), "{bad}");
    let no_id = client.call("ai_inbox", json!({"action": "dismiss"})).await;
    assert!(error_message(&no_id).contains("needs an `id`"), "{no_id}");

    // open shows without answering or marking seen.
    let opened = json_text(
        &client
            .call("ai_inbox", json!({"action": "open", "id": session}))
            .await,
    );
    assert_eq!(opened["target"]["kind"], "session", "{opened}");
    let opened = json_text(
        &client
            .call("ai_inbox", json!({"action": "open", "id": question}))
            .await,
    );
    assert_eq!(opened["target"]["kind"], "message", "{opened}");
    assert_eq!(
        ai_inbox::take_opens(&root.canonicalize().unwrap()).len(),
        1,
        "the message is asked to be shown"
    );
    let still = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(
        still["hosted"][0]["state"], "waiting_for_approval",
        "{still}"
    );
    let list = json_text(&client.call("ai_inbox", json!({})).await);
    assert_eq!(list["groups"][1]["items"][0]["seen"], false, "{list}");

    // dismiss and restore.
    let done = json_text(
        &client
            .call("ai_inbox", json!({"action": "dismiss", "id": question}))
            .await,
    );
    assert_eq!(done["dismissed"], question.as_str());
    let list = json_text(&client.call("ai_inbox", json!({"action": "list"})).await);
    assert_eq!(list["open"], 1, "{list}");
    assert_eq!(list["dismissed"][0]["id"], question.as_str());
    json_text(
        &client
            .call("ai_inbox", json!({"action": "restore", "id": question}))
            .await,
    );
    let list = json_text(&client.call("ai_inbox", json!({})).await);
    assert_eq!(list["open"], 2, "{list}");
    let _ = client.call("agent_host_stop", json!({"id": id})).await;

    // Without the `agents` right, list and open answer, dismiss and restore are refused.
    let (mut reader, other) = connect_exact(&[], |s, _| s).await;
    let list = json_text(&reader.call("ai_inbox", json!({})).await);
    assert!(list["groups"].is_array());
    let store = store_of(&other);
    let loaded = store.load();
    let messages = store.load_messages(&loaded);
    let mut ask = NewMessage::new(MessageKind::Handoff, "Over to you");
    ask.to = Some(Recipient::Actor(ai_inbox::person()));
    let plan = store
        .plan_message(
            &loaded,
            &messages,
            None,
            ask,
            &Actor::agent("codex"),
            1_800_000_000,
        )
        .unwrap();
    store.apply_message(&plan, true).unwrap();
    let handoff = format!("message:{}", plan.message.id);
    let refused = reader
        .call("ai_inbox", json!({"action": "dismiss", "id": handoff}))
        .await;
    assert!(error_message(&refused).contains("agents"), "{refused}");
    let refused = reader
        .call("ai_inbox", json!({"action": "restore", "id": handoff}))
        .await;
    assert!(error_message(&refused).contains("agents"), "{refused}");
}

#[tokio::test]
async fn agent_host_start_links_a_ticket() {
    if !super::agent_host::hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    configure_fake(&root);
    let store = store_of(&root);
    let loaded = store.load();
    let plan = store
        .plan_create(
            &loaded,
            NewItem::new(Kind::Task, "Parser fix"),
            &Actor::person("ada"),
            1_800_000_000,
        )
        .unwrap();
    store.apply(&plan, true).unwrap();
    let key = store.load().tickets[0].key.clone();

    let unknown = client
        .call(
            "agent_host_start",
            json!({"agent": "fake", "dry_run": false, "ticket": "T-ZZZZZZ"}),
        )
        .await;
    assert!(
        error_message(&unknown).contains("nothing was started"),
        "{unknown}"
    );
    let none = json_text(&client.call("ai_sessions", json!({})).await);
    let agents = none["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["kind"] == "agent");
    assert_eq!(agents.count(), 0, "{none}");

    let dry = json_text(
        &client
            .call("agent_host_start", json!({"agent": "fake", "ticket": key}))
            .await,
    );
    assert_eq!(dry["ticket"], key.as_str(), "{dry}");
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false, "ticket": key}),
            )
            .await,
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    let list = json_text(&client.call("ai_sessions", json!({})).await);
    let s = list["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id.as_str())
        .unwrap_or_else(|| panic!("{list}"));
    assert_eq!(s["ticket"], key.as_str(), "{s}");
    // The item is not changed by the link.
    let item = &store.load().tickets[0];
    assert_eq!(item.events.len(), 1, "only its creation");
    assert!(item.item.assignee.is_none());
    let _ = client.call("agent_host_stop", json!({"id": id})).await;
}
