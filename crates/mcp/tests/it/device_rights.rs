//! `SPEC-0321` AK-39 through the agent tool: `device_restrict` leaves one line that names the
//! client, the same rights again none, and a refused widening none. The test runs again in a
//! process of its own with a throwaway settings folder, so it never touches the person's.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use serde_json::json;

use super::protocol::{connect_full, is_error, json_text};

const CHILD: &str = "FERRIS_TEST_DEVICE_RIGHTS_CHILD";

#[test]
fn ak39_a_narrowing_by_an_agent_is_logged_once_with_the_client() {
    let root = std::env::temp_dir().join(format!("ferris-idea-rights-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir(&root).unwrap();
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
    let config = root.canonicalize().unwrap().join("config");
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "device_rights::child", "--nocapture"])
        .env(CHILD, &config)
        .env("FERRIS_IDEA_CONFIG_DIR", &config)
        .env("FERRIS_IDEA_KEY_FILE", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(config.join("remote/audit.jsonl").exists(), "the child ran");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn child() {
    let Some(config) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir(&config).unwrap();
    std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o700)).unwrap();
    let store = ferris_idea_remote::accept::store(&config).unwrap();
    store
        .add_device(&[7u8; 32], "phone", &["view".into(), "edit".into()])
        .unwrap();
    let fp = store.devices().unwrap()[0].fingerprint.clone();
    let (mut client, _root) = connect_full(&[ferris_idea_core::Grant::Ssh], None, None).await;
    let args = |rights: &[&str]| json!({"fingerprint": fp, "rights": rights});
    assert!(is_error(
        &client.call("device_restrict", args(&["run"])).await
    ));
    for _ in 0..2 {
        let kept = json_text(&client.call("device_restrict", args(&[])).await);
        assert_eq!(kept["rights"], json!(["view"]));
    }
    let lines = ferris_idea_remote::accept::read_log(&config, Some(&fp), 100);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let by = lines[0]["peer"].as_str().unwrap();
    assert!(by.starts_with("mcp:") && by.len() > 4, "{by}");
    assert_eq!(lines[0]["before"], json!(["view", "edit"]));
    assert_eq!(lines[0]["after"], json!(["view"]));
}
