//! SPEC-0363 AK-4 and AK-36 (the two read tools of r1): `ai_sessions` answers every session of the
//! workspace with the status word and the sentence the window draws, `agent_host_list` the same
//! sentence, and `ai_session_focus` changes only the view and refuses an unknown session — against
//! the fake ACP agent of `ferris-idea-core`'s tests (no model, no network, no credentials).

use ferris_idea_core::Grant;
use ferris_idea_core::agent_host::host_file;
use ferris_idea_core::ai_sessions::queue::Origin;
use serde_json::json;

use super::protocol::{connect_exact, error_message, json_text};

#[tokio::test]
async fn ai_sessions_answers_status_sentences() {
    if !super::agent_host::hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    std::fs::write(
        host_file(&root.with_extension("agent-permissions.toml")),
        format!(
            "[[agent]]\nid = \"fake\"\nname = \"Fake agent\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\n",
            super::agent_host::fixture("core/tests/fixtures/fake-acp-agent.sh")
        ),
    )
    .unwrap();
    let none = json_text(&client.call("ai_sessions", json!({})).await);
    assert_eq!(none["needs_you"], 0, "{none}");
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false}),
            )
            .await,
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();

    // A fresh session waiting for its first prompt is Ready and needs nobody (behaviour 5).
    let list = json_text(&client.call("ai_sessions", json!({})).await);
    let s = list["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id.as_str())
        .unwrap_or_else(|| panic!("{list}"))
        .clone();
    assert_eq!(s["kind"], "agent", "{s}");
    assert_eq!(s["status"], "Ready");
    assert_eq!(
        s["status_sentence"],
        "Fake agent is ready for your first message"
    );
    assert_eq!(s["needs_you"], false);

    // A permission request: Needs approval, counted, the same sentence in agent_host_list.
    let asked = json_text(
        &client
            .call(
                "agent_host_prompt",
                json!({"id": id, "text": "needs-approval", "wait_seconds": 10}),
            )
            .await,
    );
    assert_eq!(asked["hosted"]["state"], "waiting_for_approval", "{asked}");
    let list = json_text(&client.call("ai_sessions", json!({})).await);
    let s = &list["sessions"][0];
    assert_eq!(s["status"], "Needs approval", "{list}");
    assert_eq!(s["needs_you"], true);
    assert_eq!(list["needs_you"], 1);
    let sentence = s["status_sentence"].as_str().unwrap().to_owned();
    assert!(
        sentence.starts_with("Fake agent is waiting for your approval"),
        "{sentence}"
    );
    let hosted = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(hosted["hosted"][0]["status"], "Needs approval", "{hosted}");
    assert_eq!(hosted["hosted"][0]["status_sentence"], sentence.as_str());
    assert!(hosted["hosted"][0]["since"].as_u64().is_some());

    // ai_session_focus: the view only; an unknown session and action are refused.
    let unknown = client
        .call(
            "ai_session_focus",
            json!({"action": "show", "id": "nobody-1"}),
        )
        .await;
    assert!(error_message(&unknown).contains("no session"), "{unknown}");
    let bad = client
        .call("ai_session_focus", json!({"action": "allow"}))
        .await;
    assert!(error_message(&bad).contains("unknown action"), "{bad}");
    for args in [
        json!({"action": "show", "id": id}),
        json!({"action": "next_needs_you"}),
        json!({"action": "open_switcher"}),
        json!({"action": "close_popup"}),
    ] {
        let r = json_text(&client.call("ai_session_focus", args.clone()).await);
        assert_eq!(r["asked"], true, "{args}: {r}");
    }
    let still = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(
        still["hosted"][0]["state"], "waiting_for_approval",
        "focus answered nothing"
    );
    let _ = client.call("agent_host_stop", json!({"id": id})).await;
}

/// SPEC-0363 AK-19 (MCP part), behaviour 77: `ai_settings_sessions` reads with no right; writes
/// need `settings` and are dry runs unless `dry_run: false`; the keyboard approval setting can
/// only be set back to `pointer`, which is written at once; seconds out of range are refused.
#[tokio::test]
async fn ai_settings_sessions_keyboard_only_back_to_pointer() {
    let (mut none, _) = connect_exact(&[], |s, _| s).await;
    let read = json_text(&none.call("ai_settings_sessions", json!({})).await);
    assert_eq!(read["settings"]["keyboard_approval"], "pointer", "{read}");
    assert_eq!(read["settings"]["notify_needs_me"], true, "{read}");
    assert_eq!(read["settings"]["no_sign_of_life_secs"], 30, "{read}");
    let refused = none
        .call("ai_settings_sessions", json!({"notify_turn_end": true}))
        .await;
    assert!(error_message(&refused).contains("settings"), "{refused}");

    let (mut client, root) = connect_exact(&[Grant::Settings], |s, _| s).await;
    let file = root.join(".test-settings.toml");
    for k in ["space_twice", "system_check"] {
        let r = client
            .call(
                "ai_settings_sessions",
                json!({"keyboard_approval": k, "dry_run": false}),
            )
            .await;
        assert!(error_message(&r).contains("reserved"), "{k}: {r}");
    }
    let r = client
        .call("ai_settings_sessions", json!({"no_sign_of_life_secs": 5}))
        .await;
    assert!(error_message(&r).contains("out of range"), "{r}");
    let dry = json_text(
        &client
            .call("ai_settings_sessions", json!({"no_sign_of_life_secs": 60}))
            .await,
    );
    assert_eq!(dry["written"], false, "{dry}");
    assert_eq!(
        ferris_idea_core::load_ide_settings(&file)
            .ai
            .sessions
            .no_sign_of_life_secs,
        30
    );
    let done = json_text(
        &client
            .call(
                "ai_settings_sessions",
                json!({"no_sign_of_life_secs": 60, "dry_run": false}),
            )
            .await,
    );
    assert_eq!(done["written"], true, "{done}");
    assert_eq!(
        ferris_idea_core::load_ide_settings(&file)
            .ai
            .sessions
            .no_sign_of_life_secs,
        60
    );
    // The person switched the keyboard path on in Settings; MCP may switch it off, at once.
    let mut s = ferris_idea_core::load_ide_settings(&file);
    s.ai.sessions.keyboard_approval = ferris_idea_core::KeyboardApproval::SpaceTwice;
    ferris_idea_core::save_ide_settings(&file, &s).unwrap();
    let back = json_text(
        &client
            .call(
                "ai_settings_sessions",
                json!({"keyboard_approval": "pointer"}),
            )
            .await,
    );
    assert_eq!(back["written"], true, "{back}");
    assert_eq!(
        ferris_idea_core::load_ide_settings(&file)
            .ai
            .sessions
            .keyboard_approval,
        ferris_idea_core::KeyboardApproval::Pointer
    );
}

/// SPEC-0363 AK-36 (`ai_queue`, r3a): items queue while the agent needs the person and go in
/// order at Ready; a client edits only its own items; `add` is refused for a chat and a Claude
/// Code session; the list masks and says who added each item.
#[tokio::test]
async fn ai_queue_orders_refuses_and_waits() {
    if !super::agent_host::hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    std::fs::write(
        host_file(&root.with_extension("agent-permissions.toml")),
        format!(
            "[[agent]]\nid = \"fake\"\nname = \"Fake agent\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\n",
            super::agent_host::fixture("core/tests/fixtures/fake-acp-agent.sh")
        ),
    )
    .unwrap();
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

    // Two items while the agent waits for the person: nothing goes.
    let add = |text: &str| json!({"action": "add", "session": id, "text": text});
    let first = json_text(&client.call("ai_queue", add("first")).await);
    let mine = first["done"]["added"].as_u64().unwrap();
    let second = json_text(
        &client
            .call(
                "ai_queue",
                json!({"action": "add", "session": id, "text": "second token=sk-abcdefghijklmnopqrstuvwxyz0123456789\nmore", "chips": ["src/lib.rs"]}),
            )
            .await,
    );
    assert_eq!(second["items"].as_array().unwrap().len(), 2, "{second}");
    assert_eq!(second["heading"], "Waiting until you answer Fake agent");
    let line = second["items"][1]["first_line"].as_str().unwrap();
    assert!(
        !line.contains("sk-abcdef") && !line.contains("more"),
        "{line}"
    );
    assert_eq!(second["items"][1]["chips"][0], "src/lib.rs");

    // The person's item: a client may move or remove it, never edit it.
    let person = ferris_idea_core::ai_sessions::shared(&root)
        .queue_add(&id, "the person's", &[], Origin::Person)
        .unwrap();
    let refused = client
        .call(
            "ai_queue",
            json!({"action": "edit", "session": id, "item": person, "text": "x"}),
        )
        .await;
    assert!(
        error_message(&refused).contains("not added by this client"),
        "{refused}"
    );
    // Edited into a prompt that makes the agent ask again: once it goes, the session needs the
    // person and the item behind it stays, however late the list below is read (the queue sends
    // one item per Ready, every 250 ms; an echoing item emptied it before a slow read).
    let edited = json_text(
        &client
            .call(
                "ai_queue",
                json!({"action": "edit", "session": id, "item": mine, "text": "needs-approval"}),
            )
            .await,
    );
    assert_eq!(
        edited["items"][0]["first_line"], "needs-approval",
        "{edited}"
    );
    let moved = json_text(
        &client
            .call(
                "ai_queue",
                json!({"action": "move", "session": id, "item": person, "position": 1}),
            )
            .await,
    );
    assert_eq!(moved["done"]["moved_to"], 1);
    assert_eq!(moved["items"][0]["origin"], "person", "{moved}");

    // The rejection ends the turn: at Ready the first item goes, the rest wait.
    let request = asked["hosted"]["pending_approvals"][0]["request"]
        .as_u64()
        .unwrap_or_else(|| panic!("{asked}"));
    let _ = client
        .call(
            "agent_host_respond",
            json!({"id": id, "request": request, "option_id": "reject"}),
        )
        .await;
    let mut sent = false;
    for _ in 0..80 {
        let read = json_text(&client.call("agent_host_read", json!({"id": id})).await);
        if read.to_string().contains("echo: the person's") {
            sent = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(sent, "the head of the queue went at Ready");
    let list = json_text(
        &client
            .call("ai_queue", json!({"action": "list", "session": id}))
            .await,
    );
    assert!(
        !list["items"].as_array().unwrap().is_empty(),
        "one item per Ready: {list}"
    );
    let sessions = json_text(&client.call("ai_sessions", json!({})).await);
    assert!(sessions["sessions"][0]["queue_length"].as_u64().is_some());
    assert_eq!(sessions["sessions"][0]["queue_paused"], false);

    // Pause holds the rest; Claude Code and chats refuse a client's item.
    let paused = json_text(
        &client
            .call("ai_queue", json!({"action": "pause", "session": id}))
            .await,
    );
    assert_eq!(paused["paused"], "stopped", "{paused}");
    let cc = client
        .call(
            "ai_queue",
            json!({"action": "add", "session": "earlier-x", "text": "x"}),
        )
        .await;
    assert!(error_message(&cc).contains("no queue"), "{cc}");
    let chat = ferris_idea_core::ai_sessions::shared(&root).new_chat("model-a");
    let refused = client
        .call(
            "ai_queue",
            json!({"action": "add", "session": chat, "text": "x"}),
        )
        .await;
    assert!(
        error_message(&refused).contains("agents cannot send through the chat"),
        "{refused}"
    );
    let _ = client.call("agent_host_stop", json!({"id": id})).await;
}
