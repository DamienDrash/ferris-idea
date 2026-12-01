//! SPEC-0119 v7 AK-18: the MCP tools of the Containers gaps G1–G6 against the fake engine and the
//! fake `kubectl`.
#![cfg(unix)]

use std::path::PathBuf;

use serde_json::json;

use crate::protocol::{connect_full, is_error, json_text, tool_log};

fn fakes(
    tag: &str,
) -> (
    PathBuf,
    ferris_idea_containers::fake::FakeEngine,
    Option<ferris_idea_containers::DockerHost>,
    ferris_idea_containers::Kubectl,
) {
    let dir = PathBuf::from(format!("/tmp/idc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let engine = ferris_idea_containers::fake::FakeEngine::start(&dir.join("d.sock")).unwrap();
    let kubectl = ferris_idea_containers::Kubectl {
        program: ferris_idea_containers::fake::kubectl_script(&dir).unwrap(),
    };
    let host = Some(ferris_idea_containers::DockerHost::Unix(
        engine.socket.clone(),
    ));
    (dir, engine, host, kubectl)
}

/// Networks, volumes, prune, pause, top and files: previews change nothing, real calls need
/// `run`, refusals for used objects, exactly the listed items pruned, log entries.
#[tokio::test]
async fn docker_networks_volumes_prune_and_container_parts() {
    let (dir, engine, host, kubectl) = fakes("mcg");
    let (mut client, _root) = connect_full(&[], host.clone(), Some(kubectl.clone())).await;
    let nets = json_text(&client.call("docker_network", json!({})).await);
    assert_eq!(nets.as_array().unwrap().len(), 5);
    let d = json_text(
        &client
            .call(
                "docker_network",
                json!({"action": "inspect", "name": "shop_default"}),
            )
            .await,
    );
    assert!(!d.to_string().contains("test-only-not-a-secret"), "{d}");
    let preview = json_text(
        &client
            .call(
                "docker_network",
                json!({"action": "remove", "name": "shop_default"}),
            )
            .await,
    );
    assert_eq!(preview["refused"], "attached: web");
    let preview = json_text(
        &client
            .call("docker_volume", json!({"action": "remove", "name": "keep"}))
            .await,
    );
    assert_eq!(
        (preview["dry_run"].clone(), preview["refused"].clone()),
        (json!(true), json!(null))
    );
    let plan = json_text(
        &client
            .call("docker_prune", json!({"kind": "volumes"}))
            .await,
    );
    assert_eq!(plan["would_remove"], json!(["eeeeeeeeeeee (anonymous)"]));
    assert!(is_error(
        &client
            .call("docker_prune", json!({"kind": "everything"}))
            .await
    ));
    assert!(is_error(
        &client
            .call("docker_prune", json!({"kind": "volumes", "dry_run": false}))
            .await
    ));
    assert!(
        is_error(
            &client
                .call(
                    "docker_container",
                    json!({"container": "web", "action": "files"})
                )
                .await
        ),
        "files need the run right"
    );
    let top = json_text(
        &client
            .call(
                "docker_container",
                json!({"container": "web", "action": "top"}),
            )
            .await,
    );
    assert_eq!(top["processes"][0][2], "nginx: master process");
    let pause = json_text(
        &client
            .call(
                "docker_container",
                json!({"container": "web", "action": "pause"}),
            )
            .await,
    );
    assert_eq!(pause["dry_run"], true);
    assert!(
        !engine
            .seen()
            .iter()
            .any(|r| r.starts_with("DELETE") || r.contains("/pause")),
        "previews change nothing: {:?}",
        engine.seen()
    );
    drop(client);
    let (mut granted, root) =
        connect_full(&[ferris_idea_core::Grant::Run], host, Some(kubectl)).await;
    let done = json_text(
        &granted
            .call("docker_prune", json!({"kind": "volumes", "dry_run": false}))
            .await,
    );
    assert_eq!(done["results"][0]["removed"], true);
    assert!(is_error(
        &granted
            .call(
                "docker_volume",
                json!({"action": "remove", "name": "web-data", "dry_run": false})
            )
            .await
    ));
    let removed = json_text(
        &granted
            .call(
                "docker_network",
                json!({"action": "remove", "name": "spare", "dry_run": false}),
            )
            .await,
    );
    assert_eq!(removed["removed"], "spare");
    json_text(
        &granted
            .call(
                "docker_container",
                json!({"container": "web", "action": "pause", "dry_run": false}),
            )
            .await,
    );
    assert!(engine.seen().iter().any(|r| r.ends_with("/pause")));
    let files = json_text(
        &granted
            .call(
                "docker_container",
                json!({"container": "web", "action": "files", "path": "/etc"}),
            )
            .await,
    );
    assert_eq!(files["entries"][0]["name"], "nginx");
    let file = json_text(
        &granted
            .call(
                "docker_container",
                json!({"container": "web", "action": "read_file", "path": "/etc/hosts"}),
            )
            .await,
    );
    assert_eq!(file["text"], "127.0.0.1 localhost\n");
    let log = tool_log(&root);
    for tool in ["docker_prune", "docker_network", "docker_container"] {
        assert!(log.contains(&format!("\"tool\":\"{tool}\"")), "{log}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Kubernetes sections, YAML and describe masked, debug containers previewed and run, Compose
/// scaling previewed with the containers that go, then run (SPEC-0119 v7, SPEC-0242 v5).
#[tokio::test]
async fn kubernetes_sections_objects_debug_and_compose_scale() {
    let (dir, engine, host, kubectl) = fakes("mck");
    let _ = &engine;
    let cli = ferris_idea_containers::compose::ComposeCli {
        program: ferris_idea_containers::fake::compose_script(&dir).unwrap(),
        prefix: vec![],
    };
    let setup = |grants: &'static [ferris_idea_core::Grant]| {
        let (host, kubectl, cli) = (host.clone(), kubectl.clone(), cli.clone());
        crate::protocol::connect_custom(grants, move |server, root| {
            std::fs::write(
                root.join("compose.yaml"),
                "name: shop\nservices:\n  web:\n    image: nginx\n  worker:\n    image: busybox\n",
            )
            .unwrap();
            server
                .with_containers(host, Some(kubectl))
                .with_compose(cli)
        })
    };
    let (mut client, _root) = setup(&[]).await;
    let w = json_text(
        &client
            .call("kubernetes_resources", json!({"section": "workloads"}))
            .await,
    );
    assert_eq!(w["resources"][2]["kind"], "CronJob");
    let c = json_text(
        &client
            .call("kubernetes_resources", json!({"section": "configuration"}))
            .await,
    );
    assert_eq!(c["resources"][1]["detail"], "password, user");
    assert!(is_error(
        &client
            .call("kubernetes_resources", json!({"section": "everything"}))
            .await
    ));
    let y = json_text(
        &client
            .call(
                "kubernetes_object",
                json!({"action": "yaml", "kind": "Secret", "name": "db"}),
            )
            .await,
    );
    let text = y["text"].as_str().unwrap();
    assert!(
        text.contains("password: ••••••") && !text.contains("dGVzdC1vbmx5"),
        "{text}"
    );
    let d = json_text(
        &client
            .call(
                "kubernetes_object",
                json!({"action": "describe", "kind": "Pod", "name": "web-7d9"}),
            )
            .await,
    );
    assert!(
        !d["text"]
            .as_str()
            .unwrap()
            .contains("test-only-not-a-secret")
    );
    let preview = json_text(
        &client
            .call(
                "kubernetes_debug",
                json!({"pod": "web-7d9", "command": ["ps"]}),
            )
            .await,
    );
    assert!(
        preview["would_run"]
            .to_string()
            .contains("--image=busybox:1.36.1"),
        "{preview}"
    );
    assert!(is_error(
        &client
            .call(
                "kubernetes_debug",
                json!({"pod": "web-7d9", "command": ["ps"], "dry_run": false}),
            )
            .await
    ));
    let services = json_text(
        &client
            .call("docker_compose", json!({"action": "services"}))
            .await,
    );
    assert_eq!(services["services"][0]["line"], 3);
    let scale = json_text(
        &client
            .call(
                "docker_compose",
                json!({"action": "scale", "service": "web", "replicas": 0}),
            )
            .await,
    );
    assert_eq!(scale["would_remove"], json!(["web"]));
    assert!(
        scale["would_run"].to_string().contains("--scale"),
        "{scale}"
    );
    drop(client);
    let (mut granted, root) = setup(&[ferris_idea_core::Grant::Run]).await;
    let out = json_text(
        &granted
            .call(
                "kubernetes_debug",
                json!({"pod": "web-7d9", "command": ["ps"], "dry_run": false}),
            )
            .await,
    );
    assert_eq!(out["output"].as_str().unwrap().trim(), "debug output");
    json_text(
        &granted
            .call(
                "docker_compose",
                json!({"action": "scale", "service": "web", "replicas": 2, "dry_run": false}),
            )
            .await,
    );
    let log = std::fs::read_to_string(dir.join("compose.log")).unwrap();
    assert!(
        log.contains("up --detach --no-recreate --scale web=2 web"),
        "{log}"
    );
    let log = tool_log(&root);
    assert!(
        log.contains("\"tool\":\"kubernetes_debug\"") && log.contains("\"replicas\":2"),
        "{log}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
