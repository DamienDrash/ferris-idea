//! SPEC-0392 AK-14 and AK-15: `projects_overview` gives other projects only with the right
//! `portfolio` and then as numbers, and a paired device only what behaviour 27 allows it.

use ferris_idea_core::agent_host::host_file;
use ferris_idea_core::cockpit_settings as cs;
use ferris_idea_core::{AgentPermissions, Grant, Workspace};
use ferris_idea_mcp::IdeServer;
use serde_json::{Value, json};

use super::agent_host::{fixture, hostable};
use super::protocol::{Client, connect_exact, error_message, is_error, json_text};

fn configure(root: &std::path::Path) {
    let script = fixture("core/tests/fixtures/fake-acp-agent.sh");
    std::fs::write(
        host_file(&root.with_extension("agent-permissions.toml")),
        format!(
            "[[agent]]\nid = \"fake\"\nname = \"Fake agent\"\ncommand = \"/bin/sh\"\nargs = [\"{script}\"]\n"
        ),
    )
    .unwrap();
}

/// An agent of `client` that waits for an approval, asked with `prompt`; its id.
async fn waiting_agent(client: &mut Client) -> String {
    let start = json!({"agent": "fake", "dry_run": false});
    let started = json_text(&client.call("agent_host_start", start).await);
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    let prompt = json!({"id": id, "text": "needs-approval", "wait_seconds": 10});
    let asked = json_text(&client.call("agent_host_prompt", prompt).await);
    assert_eq!(
        asked["hosted"]["pending_approvals"][0]["title"], "Write notes.txt",
        "{asked}"
    );
    id
}

fn folder(root: &std::path::Path) -> String {
    root.file_name().unwrap().to_string_lossy().into_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn ak14_other_projects_are_numbers_and_only_with_the_right() {
    if !hostable() {
        return;
    }
    let (mut far, far_root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    configure(&far_root);
    let id = waiting_agent(&mut far).await;

    // Without the right it is refused in the same words, whether or not another project exists,
    // and nothing points to one.
    let (mut without, root) = connect_exact(&[], |s, _| s).await;
    let refused = without
        .call("projects_overview", json!({"scope": "all"}))
        .await;
    assert!(is_error(&refused), "{refused}");
    assert!(error_message(&refused).contains("portfolio"), "{refused}");
    let own = json_text(&without.call("projects_overview", json!({})).await);
    assert_eq!(own["project"], folder(&root).as_str(), "{own}");
    assert_eq!(own["tasks"], json!([]));
    for answer in [&refused, &own] {
        let text = answer.to_string();
        assert!(!text.contains(&folder(&far_root)), "{text}");
        assert!(!text.contains("other_projects"), "{text}");
    }
    let r = without
        .call("projects_overview", json!({"scope": "every"}))
        .await;
    assert!(error_message(&r).contains("`own` or `all`"), "{r}");

    // With it: the folder's name and numbers, also of a listed project nothing runs in.
    // Its settings lie in a folder of their own: other tests write the portfolio beside theirs.
    let (mut with, root) = connect_exact(&[], |_, root| {
        let permissions = AgentPermissions {
            allow: [Grant::Portfolio].into(),
            file: Some(root.join("settings/agent-permissions.toml")),
            problem: None,
        };
        IdeServer::with_permissions(Workspace::open(root).unwrap(), permissions)
            .with_plugins_dir(root.join(".test-plugins"))
    })
    .await;
    let quiet = root.with_extension("quiet-project");
    std::fs::create_dir_all(&quiet).unwrap();
    std::fs::create_dir_all(root.join("settings")).unwrap();
    let file = cs::cockpit_file(&root.join("settings/agent-permissions.toml"));
    cs::save_portfolio(&file, &[quiet.clone(), root.clone()]).unwrap();
    let all = json_text(
        &with
            .call("projects_overview", json!({"scope": "all"}))
            .await,
    );
    let others = all["other_projects"].as_array().unwrap();
    let named = |dir: &std::path::Path| {
        others
            .iter()
            .find(|o| o["project"] == folder(dir).as_str())
            .unwrap_or_else(|| panic!("{all}"))
    };
    let other = named(&far_root);
    assert_eq!(other["numbers"]["waiting"], 1, "{other}");
    assert_eq!(named(&quiet)["numbers"]["waiting"], 0);
    assert!(
        others
            .iter()
            .all(|o| o["project"] != folder(&root).as_str())
    );
    let keys: Vec<&String> = other.as_object().unwrap().keys().collect();
    assert_eq!(keys.len(), 2, "{other}");
    let text = Value::from(others.clone()).to_string();
    let temp = std::env::temp_dir().to_string_lossy().into_owned();
    for secret in [
        temp.trim_end_matches('/'),
        "needs-approval",
        "notes.txt",
        &id,
    ] {
        assert!(!text.contains(secret), "{secret}: {text}");
    }
    let _ = std::fs::remove_dir_all(&quiet);
    far.call("agent_host_stop", json!({"id": id})).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ak15_a_device_sees_what_its_rights_allow() {
    if !hostable() {
        return;
    }
    let (mine, other) = ("device:ab12:phone", "device:cd34:tablet");
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s.for_peer(mine)).await;
    configure(&root);
    let id = waiting_agent(&mut client).await;
    let server = || {
        let mut permissions = AgentPermissions::default();
        permissions.allow.insert(Grant::Agents);
        permissions.allow.insert(Grant::Portfolio);
        IdeServer::with_permissions(Workspace::open(&root).unwrap(), permissions)
    };

    // `view` only: that tasks are not shown, and no count.
    let view = server().overview_for_device(mine, false).await.unwrap();
    let keys: Vec<&String> = view.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["project", "tasks_not_shown"], "{view}");
    let said = view["tasks_not_shown"].as_str().unwrap();
    assert!(!said.chars().any(|c| c.is_ascii_digit()), "{said}");

    // The device that started it sees the task, but never the request's words.
    let seen = server().overview_for_device(mine, true).await.unwrap();
    let task = &seen["tasks"][0];
    assert_eq!(task["id"], id.as_str(), "{seen}");
    assert_eq!(task["state"], "Needs approval");
    assert_eq!(task["title"], "needs-approval");
    assert_eq!(task["requests"], 1);
    assert_eq!(seen["numbers"]["waiting"], 1);
    assert!(!seen.to_string().contains("notes.txt"), "{seen}");

    // Another device: its state only, and it waits for nobody there.
    let state = server().overview_for_device(other, true).await.unwrap();
    assert_eq!(
        state["tasks"],
        json!([{"id": id, "state": "Needs approval", "withheld": true}])
    );
    assert_eq!(state["numbers"]["waiting"], 0);

    // Other projects are not a device's to ask for, whatever the project gives agents.
    let (mut device, _) =
        connect_exact(&[Grant::Agents, Grant::Portfolio], |s, _| s.for_peer(other)).await;
    let refused = device
        .call("projects_overview", json!({"scope": "all"}))
        .await;
    assert!(is_error(&refused), "{refused}");
    assert!(error_message(&refused).contains("one project at a time"));
    client.call("agent_host_stop", json!({"id": id})).await;
}
