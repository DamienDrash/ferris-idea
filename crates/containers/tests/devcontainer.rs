//! SPEC-0371 AK-6: a dev container workspace started and stopped against the fake Engine API.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use ferris_idea_containers::DockerHost;
use ferris_idea_containers::devcontainer::private::Network;
use ferris_idea_containers::devcontainer::up::{Isolation, UpError, container_name, down, up};
use ferris_idea_containers::devcontainer::{Plan, Switches, plan};
use ferris_idea_containers::fake::FakeEngine;

fn scratch(tag: &str) -> PathBuf {
    // Unix socket paths are short: keep them under /tmp.
    let p = PathBuf::from(format!("/tmp/idw-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(p.join("shop/.devcontainer")).unwrap();
    p
}

fn workspace(dir: &Path, text: &str) -> Plan {
    let project = dir.join("shop");
    let file = project.join(".devcontainer/devcontainer.json");
    std::fs::write(&file, text).unwrap();
    plan(&project, &file).unwrap()
}

const FILE: &str = r#"{
  "image": "alpine:3",
  "remoteUser": "dev",
  "forwardPorts": [3000],
  "postCreateCommand": "echo made",
  "onCreateCommand": ["make", "setup"],
  "postStartCommand": {"b": "echo b", "a": "echo a"}
}"#;

#[test]
fn a_start_is_fresh_hardened_and_runs_the_commands_in_order() {
    let dir = scratch("up");
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    let host = DockerHost::Unix(engine.socket.clone());
    let plan = workspace(&dir, FILE);
    let name = container_name(&plan);

    let first = up(&host, &plan, Isolation::Prefer, &Network::Open).unwrap();
    assert_eq!(first.name, name);
    assert_eq!(first.runtime, "runc");
    assert_eq!(first.ports, ["127.0.0.1:49153 → 3000"]);
    assert!(first.loosened.is_empty());
    let ran: Vec<(&str, Option<&str>, &str)> = first
        .steps
        .iter()
        .map(|s| {
            (
                s.stage,
                s.name.as_deref(),
                s.output.lines().next().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        ran,
        [
            ("onCreateCommand", None, "ran: make setup"),
            ("postCreateCommand", None, "ran: /bin/sh -c echo made"),
            ("postStartCommand", Some("a"), "ran: /bin/sh -c echo a"),
            ("postStartCommand", Some("b"), "ran: /bin/sh -c echo b"),
        ]
    );
    let body = &engine.created()[0];
    assert_eq!(body["HostConfig"]["CapDrop"], serde_json::json!(["ALL"]));
    assert_eq!(
        body["HostConfig"]["SecurityOpt"],
        serde_json::json!(["no-new-privileges:true"])
    );
    assert!(body["HostConfig"].get("Runtime").is_none());

    // The second start removes the first container and pulls again.
    engine.offer_runtime("runsc");
    let second = up(&host, &plan, Isolation::Gvisor, &Network::Open).unwrap();
    assert_ne!(second.container, first.container);
    assert_eq!(second.runtime, "runsc");
    assert_eq!(engine.created()[1]["HostConfig"]["Runtime"], "runsc");
    let seen = engine.seen();
    let order: Vec<&str> = seen
        .iter()
        .map(String::as_str)
        .filter(|r| {
            r.starts_with("DELETE")
                || r.starts_with("POST /images/create")
                || r.starts_with("POST /containers/create")
        })
        .collect();
    assert_eq!(
        order,
        [
            "POST /images/create?fromImage=alpine&tag=3".to_owned(),
            format!("POST /containers/create?name={name}"),
            format!("DELETE /containers/{name}?force=1&v=1"),
            "POST /images/create?fromImage=alpine&tag=3".to_owned(),
            format!("POST /containers/create?name={name}"),
        ]
    );

    assert!(down(&host, &plan).unwrap());
    assert!(!down(&host, &plan).unwrap());
    assert!(!host.containers().unwrap().iter().any(|c| c.name == name));
}

#[test]
fn refusals_missing_gvisor_failing_commands_and_foreign_names() {
    let dir = scratch("no");
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    let host = DockerHost::Unix(engine.socket.clone());

    let refused = workspace(&dir, r#"{"image": "alpine:3", "privileged": true}"#);
    assert!(matches!(
        up(&host, &refused, Isolation::Prefer, &Network::Open),
        Err(UpError::Refused(r)) if r[0].property == "privileged"
    ));
    let plain = workspace(&dir, r#"{"image": "alpine:3"}"#);
    assert!(matches!(
        up(&host, &plain, Isolation::Gvisor, &Network::Open),
        Err(UpError::NoGvisor)
    ));
    assert!(engine.created().is_empty());

    let failing = workspace(
        &dir,
        r#"{"image": "alpine:3", "postCreateCommand": "exit 3"}"#,
    );
    let Err(UpError::Step { step, container }) =
        up(&host, &failing, Isolation::Prefer, &Network::Open)
    else {
        panic!("the failing command is reported")
    };
    assert_eq!((step.stage, step.exit_code), ("postCreateCommand", Some(3)));
    assert!(
        host.containers()
            .unwrap()
            .iter()
            .any(|c| container.starts_with(&c.id))
    );

    let loose = workspace(&dir, r#"{"image": "alpine:3"}"#).with_switches(Switches {
        debugger: true,
        sudo: true,
    });
    let started = up(&host, &loose, Isolation::Prefer, &Network::Open).unwrap();
    assert_eq!(started.loosened.len(), 2);
    let body = engine.created().pop().unwrap();
    assert_eq!(body["HostConfig"]["SecurityOpt"], serde_json::json!([]));

    // A container of the workspace's name that is not the workspace's stays untouched.
    let other = workspace(&dir, r#"{"image": "alpine:3", "name": "other"}"#);
    let mut moved = other.clone();
    moved.project = dir.clone();
    engine.outside_create(&container_name(&moved), "alpine:3");
    assert!(matches!(
        up(&host, &moved, Isolation::Prefer, &Network::Open),
        Err(UpError::Foreign(_))
    ));
}

/// SPEC-0371 v4: a workspace from `build.dockerfile` is built with the base pulled again, from a
/// context with `.dockerignore` applied, tagged with the workspace's name; a failing build is
/// reported with its output.
#[test]
fn a_workspace_from_a_dockerfile_is_built_fresh() {
    let dir = scratch("build");
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    let host = DockerHost::Unix(engine.socket.clone());
    let project = dir.join("shop");
    std::fs::write(project.join(".devcontainer/Dockerfile"), "FROM alpine\n").unwrap();
    std::fs::create_dir_all(project.join("target")).unwrap();
    std::fs::write(project.join("target/big"), "x").unwrap();
    std::fs::write(project.join("main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(project.join(".dockerignore"), "target\n").unwrap();
    let plan = workspace(
        &dir,
        r#"{"build": {"dockerfile": "Dockerfile", "context": "..", "args": {"NAME": "${localWorkspaceFolderBasename}"}},
            "postCreateCommand": "echo built"}"#,
    );
    let started = up(&host, &plan, Isolation::Prefer, &Network::Open).unwrap();
    assert_eq!(
        started.steps[0].output.lines().next(),
        Some("ran: /bin/sh -c echo built")
    );
    let builds = engine.builds();
    let (path, names) = &builds[0];
    assert!(
        path.contains("dockerfile=.devcontainer%2FDockerfile"),
        "{path}"
    );
    assert!(
        path.contains("&pull=1") && path.contains(&format!("t={}", started.name)),
        "{path}"
    );
    assert!(
        path.contains("buildargs=%7B%22NAME%22%3A%22shop%22%7D"),
        "{path}"
    );
    assert!(names.contains(&"main.rs".to_owned()), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("target")), "{names:?}");
    assert_eq!(engine.created()[0]["Image"], started.name);
    assert!(
        !engine
            .seen()
            .iter()
            .any(|r| r.starts_with("POST /images/create")),
        "a build pulls through the build, not as an image"
    );

    let broken = workspace(
        &dir,
        r#"{"build": {"dockerfile": "Dockerfile", "target": "broken"}}"#,
    );
    let Err(UpError::Build { message, output }) =
        up(&host, &broken, Isolation::Prefer, &Network::Open)
    else {
        panic!("a failing build is reported")
    };
    assert!(message.contains("non-zero code"), "{message}");
    assert!(output.contains("Step 1/2"), "{output}");
}

/// Serves one feature from memory: the manifest, then the layer, checked by their digests.
struct Registry {
    manifest: Vec<u8>,
    layer: Vec<u8>,
}

impl ferris_idea_containers::devcontainer::install::Transport for Registry {
    fn get(
        &self,
        url: &str,
        _: &[(String, String)],
        _: usize,
    ) -> Result<ferris_idea_containers::devcontainer::install::Reply, String> {
        let body = if url.contains("/manifests/") {
            self.manifest.clone()
        } else if url.contains("/blobs/") {
            self.layer.clone()
        } else {
            return Err(format!("unexpected {url}"));
        };
        Ok(ferris_idea_containers::devcontainer::install::Reply {
            status: 200,
            headers: Vec::new(),
            body,
        })
    }
}

fn sha256(b: &[u8]) -> String {
    use sha2::Digest;
    let hex: String = sha2::Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect();
    format!("sha256:{hex}")
}

#[test]
fn features_are_fetched_checked_and_built_on_the_image() {
    use ferris_idea_containers::devcontainer::context::append_file;
    use ferris_idea_containers::devcontainer::install::LAYER_MEDIA;
    use ferris_idea_containers::devcontainer::up::up_with;

    let dir = scratch("feat");
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    let host = DockerHost::Unix(engine.socket.clone());
    let mut layer = Vec::new();
    append_file(
        &mut layer,
        "devcontainer-feature.json",
        0o644,
        br#"{"id": "node"}"#,
    )
    .unwrap();
    append_file(&mut layer, "install.sh", 0o755, b"#!/bin/sh\n").unwrap();
    layer.resize(layer.len() + 1024, 0);
    let manifest = serde_json::json!({"layers": [
        {"mediaType": LAYER_MEDIA, "digest": sha256(&layer), "size": layer.len()}]})
    .to_string()
    .into_bytes();
    let reference = format!(
        "ghcr.io/devcontainers/features/node:1@{}",
        sha256(&manifest)
    );
    let text = serde_json::json!({"image": "alpine:3", "features": {reference: {"version": "20"}}});
    let plan = workspace(&dir, &text.to_string())
        .with_registries(&["ghcr.io/devcontainers/features".to_owned()]);
    assert!(plan.can_start(), "{:?}", plan.refused);

    let registry = Registry {
        manifest: manifest.clone(),
        layer: layer.clone(),
    };
    let started = up_with(&host, &plan, Isolation::Prefer, &Network::Open, &registry).unwrap();
    assert_eq!(started.features.last().unwrap(), "1 feature(s) installed");
    let (path, names) = engine.builds().pop().unwrap();
    assert!(
        path.contains("pull=0") && path.contains(&format!("t={}", started.name)),
        "{path}"
    );
    assert_eq!(names, ["features/0.tar", "features/0.env", "Dockerfile"]);
    assert_eq!(engine.created()[0]["Image"], started.name);

    // A layer that does not match its digest stops the start before anything is built.
    let mut tampered = layer;
    tampered[600] ^= 1;
    let registry = Registry {
        manifest,
        layer: tampered,
    };
    let builds = engine.builds().len();
    let err = up_with(&host, &plan, Isolation::Prefer, &Network::Open, &registry).unwrap_err();
    assert!(
        matches!(err, UpError::Feature(ref e) if e.contains("does not match")),
        "{err}"
    );
    assert_eq!(engine.builds().len(), builds);

    // SPEC-0371 v8 AK-15: gVisor asked for, but the features' build would run in runc.
    engine.offer_runtime("runsc");
    let seen = engine.seen().len();
    let err = up_with(&host, &plan, Isolation::Gvisor, &Network::Open, &registry).unwrap_err();
    assert!(
        matches!(err, UpError::BuildOutsideGvisor(ref r) if r == "runc"),
        "{err}"
    );
    assert_eq!(engine.seen()[seen..], ["GET /info"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Decodes a query value encoded byte by byte.
fn decode(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            out.push(u8::from_str_radix(&v[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

/// SPEC-0371 v8 AK-15: the build request has fixed keys only, whatever the file says; the build's
/// runtime is named beside the container's; gVisor asked for refuses a build outside it.
#[test]
fn the_build_request_is_fixed_and_its_runtime_named() {
    let dir = scratch("v8");
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    let host = DockerHost::Unix(engine.socket.clone());
    std::fs::write(dir.join("shop/.devcontainer/Dockerfile"), "FROM alpine\n").unwrap();
    let hostile = r#"{"build": {"dockerfile": "Dockerfile",
        "target": "dev&networkmode=host&extrahosts=a:1",
        "args": {"A": "1&securityopt=x=y", "B&network=host": "2"}}}"#;
    let plan = workspace(&dir, hostile);
    assert!(plan.can_start(), "{:?}", plan.refused);
    engine.offer_runtime("runsc");

    // gVisor asked for, runc the default: nothing is removed, pulled, built or created.
    let seen = engine.seen().len();
    let err = up(&host, &plan, Isolation::Gvisor, &Network::Open).unwrap_err();
    assert!(
        matches!(err, UpError::BuildOutsideGvisor(ref r) if r == "runc"),
        "{err}"
    );
    assert!(err.to_string().contains("default runtime runc"), "{err}");
    assert_eq!(engine.seen()[seen..], ["GET /info"]);
    assert!(engine.builds().is_empty() && engine.created().is_empty());

    let started = up(&host, &plan, Isolation::Prefer, &Network::Open).unwrap();
    assert_eq!(started.runtime, "runsc");
    assert_eq!(started.build_runtime.as_deref(), Some("runc"));
    let (path, _) = engine.builds().pop().unwrap();
    let query = path.strip_prefix("/build?").unwrap();
    let pairs: Vec<(&str, String)> = query
        .split('&')
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap();
            (k, decode(v))
        })
        .collect();
    let keys: Vec<&str> = pairs.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        keys,
        [
            "dockerfile",
            "t",
            "pull",
            "rm",
            "forcerm",
            "target",
            "buildargs"
        ],
        "{path}"
    );
    let value = |k: &str| pairs.iter().find(|(key, _)| *key == k).unwrap().1.clone();
    assert_eq!(value("target"), "dev&networkmode=host&extrahosts=a:1");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&value("buildargs")).unwrap(),
        serde_json::json!({"A": "1&securityopt=x=y", "B&network=host": "2"})
    );
    assert_eq!(
        value("dockerfile"),
        "Dockerfile",
        "the context is the file's folder"
    );

    // runsc as the engine's default: the build runs in gVisor too.
    engine.default_runtime("runsc");
    let started = up(&host, &plan, Isolation::Gvisor, &Network::Open).unwrap();
    assert_eq!(started.runtime, "runsc");
    assert_eq!(started.build_runtime.as_deref(), Some("runsc"));

    // A start from an image builds nothing and names no build runtime.
    let image = workspace(&dir, r#"{"image": "alpine:3"}"#);
    assert_eq!(
        up(&host, &image, Isolation::Gvisor, &Network::Open)
            .unwrap()
            .build_runtime,
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}
