//! SPEC-0388 behaviour 65, AK-15: `agent_rights` gives the table of Permissions & Access and the two
//! outside switches; other projects only with the right for them, and nothing is granted or switched.

use ferris_idea_core::{Grant, IdeSettings, add_grant, save_ide_settings};
use serde_json::{Value, json};

use super::protocol::{connect_exact, error_message, is_error, json_text};

#[tokio::test]
async fn ak15_the_table_of_the_rights_is_read_and_nothing_is_granted() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let root = root.canonicalize().unwrap();
    let file = root.with_extension("agent-permissions.toml");
    let other = root.with_extension("other-project");
    std::fs::create_dir_all(&other).unwrap();
    for g in [Grant::Run, Grant::Trust] {
        add_grant(&file, &root, g).unwrap();
    }
    add_grant(&file, &other, Grant::Http).unwrap();
    let settings = root.join(".test-settings.toml");
    let mut ide = IdeSettings::default();
    ide.mcp.http = true;
    save_ide_settings(&settings, &ide).unwrap();
    let before = std::fs::read(&file).unwrap();

    let table = json_text(&client.call("agent_rights", json!({})).await);
    assert_eq!(
        table["projects"],
        json!([{"project": root, "this_workspace": true, "granted": ["trust", "run"]}])
    );
    assert_eq!(
        table["switches"],
        json!({"mcp_over_http": true, "operate_window": false})
    );
    let rights = table["rights"].as_array().unwrap();
    assert_eq!(rights.len(), Grant::ALL.len());
    let trust = rights.iter().find(|r| r["right"] == "trust").unwrap();
    assert_eq!(
        (&trust["name"], &trust["lowers_security"]),
        (&json!("Trust the project"), &json!(true))
    );
    assert!(!table.to_string().contains("other-project"), "{table}");

    // The folders of other projects need the right for them.
    let refused = client.call("agent_rights", json!({"scope": "all"})).await;
    assert!(is_error(&refused), "{refused}");
    let text = error_message(&refused);
    assert!(text.contains("recent-projects"), "{text}");
    assert!(!text.contains("other-project"), "{text}");
    let wrong = client.call("agent_rights", json!({"grant": "run"})).await;
    assert!(is_error(&wrong), "{wrong}");
    assert_eq!(std::fs::read(&file).unwrap(), before, "nothing is granted");
    std::fs::remove_dir_all(&other).unwrap();
}

#[tokio::test]
async fn ak15_every_project_with_the_right_for_the_others() {
    let (mut client, root) = connect_exact(&[Grant::RecentProjects], |s, _| s).await;
    let root = root.canonicalize().unwrap();
    let file = root.with_extension("agent-permissions.toml");
    let other = root.with_extension("with-http");
    std::fs::create_dir_all(&other).unwrap();
    add_grant(&file, &other, Grant::Http).unwrap();
    let table = json_text(&client.call("agent_rights", json!({"scope": "all"})).await);
    let projects: Vec<(Value, Value)> = (table["projects"].as_array().unwrap().iter())
        .map(|p| (p["project"].clone(), p["granted"].clone()))
        .collect();
    assert_eq!(
        projects,
        [(json!(root), json!([])), (json!(other), json!(["http"]))]
    );
    // A file that cannot be read grants nothing and says so.
    std::fs::write(&file, "no toml").unwrap();
    let table = json_text(&client.call("agent_rights", json!({})).await);
    assert_eq!(table["projects"][0]["granted"], json!([]));
    assert!(table["problem"].is_string(), "{table}");
    std::fs::remove_dir_all(&other).unwrap();
}
