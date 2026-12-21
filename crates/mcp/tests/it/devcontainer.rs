//! SPEC-0371 AK-7: `devcontainer_plan`, `devcontainer_up` and `devcontainer_down` against the fake
//! engine: the plan with refusals and the person's switches, dry runs that change nothing, the
//! `run` right and project trust for real starts, log entries.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::protocol::{connect_custom, is_error, json_text, tool_log};

const FILE: &str = r#"{
  // SPEC-0371 AK-7
  "image": "alpine:3",
  "forwardPorts": [3000],
  "postCreateCommand": "echo made",
}"#;

/// A private settings folder with its trust file, the fake engine and its host.
fn fakes(
    tag: &str,
) -> (
    PathBuf,
    ferris_idea_containers::fake::FakeEngine,
    ferris_idea_containers::DockerHost,
) {
    let dir = PathBuf::from(format!("/tmp/idv-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let engine = ferris_idea_containers::fake::FakeEngine::start(&dir.join("d.sock")).unwrap();
    let host = ferris_idea_containers::DockerHost::Unix(engine.socket.clone());
    (dir, engine, host)
}

fn write_config(root: &Path, text: &str) {
    std::fs::create_dir_all(root.join(".devcontainer")).unwrap();
    std::fs::write(root.join(".devcontainer/devcontainer.json"), text).unwrap();
}

#[tokio::test]
async fn plan_switches_dry_runs_and_real_starts() {
    let (dir, engine, host) = fakes("mcp");
    let trust_file = dir.join("settings/trusted-projects.toml");
    let settings = ferris_idea_core::trust::TrustSettings {
        file: Some(trust_file.clone()),
        ..Default::default()
    };
    let (mut client, root) = connect_custom(&[], |server, _| {
        server
            .with_containers(Some(host.clone()), None)
            .with_trust(settings)
    })
    .await;
    assert!(is_error(&client.call("devcontainer_plan", json!({})).await));
    write_config(&root, FILE);

    let plan = json_text(&client.call("devcontainer_plan", json!({})).await);
    assert_eq!(plan["configs"], json!([".devcontainer/devcontainer.json"]));
    assert_eq!(plan["can_start"], true);
    assert_eq!(plan["loosened"], json!([]));
    assert_eq!(plan["plan"]["ports"][0]["container"], 3000);
    assert!(is_error(
        &client
            .call("devcontainer_plan", json!({"config": "../elsewhere.json"}))
            .await
    ));

    // The person's switches come from their settings folder only.
    std::fs::write(
        dir.join("settings/devcontainer-hardening.json"),
        json!({root.display().to_string(): {"sudo": true}}).to_string(),
    )
    .unwrap();
    let plan = json_text(&client.call("devcontainer_plan", json!({})).await);
    assert_eq!(plan["loosened"], json!(["sudo: no-new-privileges off"]));

    let preview = json_text(&client.call("devcontainer_up", json!({})).await);
    assert_eq!(preview["dry_run"], true);
    assert_eq!(preview["loosened"], json!(["sudo: no-new-privileges off"]));
    let preview = json_text(&client.call("devcontainer_down", json!({})).await);
    assert_eq!(preview["dry_run"], true);
    assert!(engine.created().is_empty(), "previews change nothing");
    assert!(
        is_error(
            &client
                .call("devcontainer_up", json!({"dry_run": false}))
                .await
        ),
        "a real start needs the run right"
    );
    assert!(is_error(
        &client
            .call("devcontainer_up", json!({"isolation": "vm"}))
            .await
    ));
    drop(client);

    let settings = ferris_idea_core::trust::TrustSettings {
        file: Some(trust_file),
        ..Default::default()
    };
    let h = host.clone();
    let (mut granted, root2) = connect_custom(&[ferris_idea_core::Grant::Run], |server, _| {
        server.with_containers(Some(h), None).with_trust(settings)
    })
    .await;
    write_config(&root2, FILE);
    let started = json_text(
        &granted
            .call("devcontainer_up", json!({"dry_run": false}))
            .await,
    );
    let s = &started["started"];
    assert_eq!(s["runtime"], "runc");
    assert_eq!(
        s["build_runtime"],
        json!(null),
        "a start from an image builds nothing"
    );
    assert_eq!(s["ports"], json!(["127.0.0.1:49153 → 3000"]));
    assert_eq!(s["steps"][0]["stage"], "postCreateCommand");
    assert_eq!(
        engine.created()[0]["HostConfig"]["SecurityOpt"],
        json!(["no-new-privileges:true"]),
        "the switch file names the other project"
    );
    assert!(is_error(
        &granted
            .call(
                "devcontainer_up",
                json!({"dry_run": false, "isolation": "gvisor"})
            )
            .await
    ));
    let down = json_text(
        &granted
            .call("devcontainer_down", json!({"dry_run": false}))
            .await,
    );
    assert_eq!(down["removed"], true);
    let log = tool_log(&root2);
    assert!(
        log.contains("\"tool\":\"devcontainer_up\"")
            && log.contains("\"tool\":\"devcontainer_down\""),
        "{log}"
    );
}

#[tokio::test]
async fn an_untrusted_project_does_not_start() {
    let (dir, engine, host) = fakes("untrusted");
    let settings = ferris_idea_core::trust::TrustSettings::with_file(
        &dir.join("settings/trusted-projects.toml"),
    );
    let (mut client, root) = connect_custom(&[ferris_idea_core::Grant::Run], |server, _| {
        server
            .with_containers(Some(host), None)
            .with_trust(settings)
    })
    .await;
    write_config(&root, FILE);
    let refused = client
        .call("devcontainer_up", json!({"dry_run": false}))
        .await;
    assert!(is_error(&refused), "{refused}");
    assert!(engine.created().is_empty());
    let plan = json_text(&client.call("devcontainer_plan", json!({})).await);
    assert_eq!(plan["can_start"], true, "reading the plan needs no trust");
}

#[tokio::test]
async fn features_follow_the_persons_allow_list() {
    let (dir, _engine, host) = fakes("feat");
    let settings = ferris_idea_core::trust::TrustSettings {
        file: Some(dir.join("settings/trusted-projects.toml")),
        ..Default::default()
    };
    let (mut client, root) = connect_custom(&[], |server, _| {
        server
            .with_containers(Some(host.clone()), None)
            .with_trust(settings)
    })
    .await;
    let digest = format!("sha256:{}", "ab".repeat(32));
    let feature = format!("ghcr.io/devcontainers/features/node:1@{digest}");
    write_config(
        &root,
        &json!({"image": "alpine:3", "features": {feature.clone(): {"version": "20"}}}).to_string(),
    );
    let refusals = |plan: &serde_json::Value| -> Vec<String> {
        plan["plan"]["refused"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["property"].as_str().unwrap().to_owned())
            .collect()
    };
    let plan = json_text(&client.call("devcontainer_plan", json!({})).await);
    assert_eq!(plan["plan"]["features"][0]["digest"], digest);
    assert_eq!(plan["plan"]["features"][0]["options"]["version"], "20");
    assert_eq!(refusals(&plan), [format!("features.{feature}")]);

    // A list inside the project is never read; the person's list allows the path.
    std::fs::write(
        root.join("devcontainer-features.json"),
        json!({"registries": ["ghcr.io"]}).to_string(),
    )
    .unwrap();
    let plan = json_text(&client.call("devcontainer_plan", json!({})).await);
    assert_eq!(refusals(&plan).len(), 1);
    std::fs::write(
        dir.join("settings/devcontainer-features.json"),
        json!({"registries": ["ghcr.io/devcontainers/features"]}).to_string(),
    )
    .unwrap();
    let plan = json_text(&client.call("devcontainer_plan", json!({})).await);
    assert!(refusals(&plan).is_empty());
    assert_eq!(plan["can_start"], true);
    let _ = std::fs::remove_dir_all(&dir);
}
