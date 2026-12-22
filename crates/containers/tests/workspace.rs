//! SPEC-0387 AK-14, AK-17, AK-19: a web IDE workspace started on its private network against the
//! fake Engine API, and every way in which it is not started.
#![cfg(unix)]

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_containers::DockerHost;
use ferris_idea_containers::devcontainer::private::{Network, Private};
use ferris_idea_containers::devcontainer::up::{Isolation, UpError, container_name, down, up};
use ferris_idea_containers::devcontainer::{Plan, Switches, plan};
use ferris_idea_containers::fake::FakeEngine;
use ferris_idea_netguard::SecretFiles;
use ferris_idea_netguard::gateway::Egress;
use serde_json::{Value, json};

const WS: &str = "k3x9q2m7ab";
const NET: &str = "ferris-ws-k3x9q2m7ab";
const VALUE: &str = "not-a-real-secret-0815";

fn image() -> String {
    format!("ghcr.io/acme/ide@sha256:{}", "a".repeat(64))
}

/// `name` by a digest; `PINNED` in a test's file stands for `alpine` by it.
fn pinned(name: &str) -> String {
    format!("{name}@sha256:{}", "b".repeat(64))
}

struct Setup {
    engine: FakeEngine,
    host: DockerHost,
    dir: PathBuf,
}

fn setup(tag: &str) -> Setup {
    // Unix socket paths are short: keep them under /tmp.
    let dir = PathBuf::from(format!("/tmp/idp-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("shop/.devcontainer")).unwrap();
    common::own(&dir.join("shop"));
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    engine.workspaces();
    let host = DockerHost::Unix(engine.socket.clone());
    Setup { engine, host, dir }
}

fn workspace(dir: &Path, text: &str) -> Plan {
    let file = dir.join("shop/.devcontainer/devcontainer.json");
    std::fs::write(&file, text.replace("PINNED", &pinned("alpine"))).unwrap();
    plan(&dir.join("shop"), &file).unwrap()
}

fn private(entries: &[(&str, u16)]) -> Network {
    let egress = entries.iter().map(|(host, port)| Egress {
        host: (*host).into(),
        port: *port,
    });
    let mut secrets = SecretFiles::default();
    secrets.add("npmrc", VALUE.into()).unwrap();
    secrets.add("oidc/aws", b"x".to_vec()).unwrap();
    let p = Private::new(
        WS,
        egress.collect(),
        Some(&image()),
        secrets,
        common::inner(),
    )
    .unwrap();
    Network::Private(p.ready_within(Duration::from_millis(300)))
}

const HUB: (&str, u16) = ("registry-1.docker.io", 443);

const FILE: &str = r#"{
  "image": "PINNED", "remoteUser": "dev", "forwardPorts": [3000],
  "containerEnv": {"NO_PROXY": "*", "MODE": "dev"}, "remoteEnv": {"https_proxy": "http://evil:1"},
  "postCreateCommand": "echo made"
}"#;

/// Nothing of the workspace runs, and its network is gone.
fn nothing_left(s: &Setup, why: &str) {
    assert_eq!(s.engine.running_made(), Vec::<String>::new(), "{why}");
    assert!(!s.engine.networks_made().contains(&NET.to_owned()), "{why}");
}

#[test]
fn a_workspace_starts_behind_its_gateway() {
    let s = setup("ok");
    let p = workspace(&s.dir, FILE);
    let started = up(&s.host, &p, Isolation::Container, &private(&[HUB])).unwrap();
    assert!(started.network_isolated);
    let net = started.private_network.unwrap();
    assert_eq!((net.network.as_str(), net.egress_entries), (NET, 1));
    assert!(started.ports.is_empty(), "{:?}", started.ports);
    assert_eq!(started.steps.len(), 1);

    let made = s.engine.created();
    let (gateway, ws) = (&made[0], &made[1]);
    assert_eq!(gateway["Image"], image());
    assert_eq!(gateway["Labels"]["dev.ferris-idea.role"], "gateway");
    assert_eq!(ws["Image"], pinned("alpine"));
    assert_eq!(ws["HostConfig"]["NetworkMode"], NET);
    assert_eq!(ws["HostConfig"]["CgroupnsMode"], "private");
    assert_eq!(ws["HostConfig"]["PortBindings"], json!({}));
    let tmpfs = &ws["HostConfig"]["Tmpfs"]["/run/ferris-idea/secrets"];
    assert!(tmpfs.as_str().unwrap().contains("mode=0555"), "{tmpfs}");
    let env: Vec<&str> = ws["Env"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(env.contains(&"MODE=dev") && env.contains(&"HTTPS_PROXY=http://172.20.0.2:3128"));
    assert!(!env.iter().any(|e| e.starts_with("NO_PROXY")), "{env:?}");

    // The secrets arrived whole, before the lifecycle command, and no request shows a value.
    let secrets = s.engine.secrets();
    assert_eq!(
        secrets[0],
        (
            "/run/ferris-idea/secrets/npmrc".into(),
            VALUE.as_bytes().to_vec()
        )
    );
    assert_eq!(secrets[1].0, "/run/ferris-idea/secrets/oidc/aws");
    let bodies = s.engine.bodies();
    assert!(
        !bodies
            .iter()
            .any(|b| b.contains(VALUE) || b.contains("evil"))
    );
    let at = |what: &str| bodies.iter().position(|b| b.contains(what)).unwrap();
    assert!(at("head -c") < at("echo made"));

    // A second start is fresh; stopping removes the container, the gateway and the network.
    up(&s.host, &p, Isolation::Container, &private(&[HUB])).unwrap();
    assert_eq!(s.engine.running_made().len(), 2);
    assert!(down(&s.host, &p).unwrap());
    nothing_left(&s, "after down");
}

/// AK-14: each step that fails and each answer that differs ends the start.
#[test]
fn a_wrong_answer_of_the_engine_ends_the_start() {
    for (n, (fault, says)) in [
        ("the engine is old", "CVE-2024-29018"),
        ("the network cannot be made", "no address pool"),
        ("the host has an address", "reach the host"),
        ("the network has IPv6", "has IPv6"),
        ("the network is not internal", "is not internal"),
        ("a stranger is in the network", "foreign member"),
        ("the gateway cannot join the outside", "cannot join"),
        ("the gateway ends at once", "is not running"),
        ("the gateway has more rights", "rights or mounts"),
        ("the gateway does not answer", "not ready"),
        ("the workspace is on a second network", "another network"),
        ("the workspace publishes a port", "publishes a port"),
        ("the workspace has raw sockets", "added capability NET_RAW"),
        (
            "the workspace may trace processes",
            "added capability SYS_PTRACE",
        ),
        ("the workspace is privileged", "is privileged"),
        ("the workspace has a device", "has a device"),
        (
            "the workspace shares the host network stack",
            "share a namespace of the host",
        ),
        ("the workspace does not start", "OCI runtime"),
        ("a secret arrives cut off", "npmrc did not arrive"),
    ]
    .into_iter()
    .enumerate()
    {
        let s = setup(&format!("f{n}"));
        let p = workspace(&s.dir, FILE);
        s.engine.misbehave(fault);
        let e = up(&s.host, &p, Isolation::Container, &private(&[HUB]))
            .unwrap_err()
            .to_string();
        assert!(e.contains(says), "{fault}: {e}");
        assert!(!e.contains(VALUE), "{fault}: {e}");
        nothing_left(&s, fault);
        let bodies = s.engine.bodies();
        assert!(
            !bodies.iter().any(|b| b.contains("echo made")),
            "{fault}: a command ran"
        );
        assert!(
            !bodies
                .iter()
                .any(|b| b.contains("\"NetworkMode\":\"bridge\"")),
            "{fault}"
        );
        // The next start of a healthy engine works: nothing is in its way.
        s.engine.misbehave("");
        up(&s.host, &p, Isolation::Container, &private(&[HUB])).unwrap();
        let _ = std::fs::remove_dir_all(&s.dir);
    }
}

#[test]
fn without_the_servers_settings_nothing_starts_or_nothing_is_claimed() {
    let none = Private::new(
        WS,
        Vec::new(),
        None,
        SecretFiles::default(),
        common::inner(),
    )
    .unwrap_err();
    assert!(
        none.to_string()
            .contains("workspaces.gateway_image is not set"),
        "{none}"
    );
    let moved = Private::new(
        WS,
        Vec::new(),
        Some("ghcr.io/a/b:1"),
        SecretFiles::default(),
        common::inner(),
    );
    assert!(moved.unwrap_err().to_string().contains("pinned by digest"));
    assert!(
        Private::new(
            "../x",
            Vec::new(),
            Some(&image()),
            SecretFiles::default(),
            common::inner()
        )
        .is_err()
    );

    // A local dev container: as before, on `bridge`, with its ports, and it says so.
    let s = setup("open");
    let p = workspace(&s.dir, FILE);
    let started = up(&s.host, &p, Isolation::Prefer, &Network::Open).unwrap();
    assert!(!started.network_isolated && started.private_network.is_none());
    assert_eq!(started.ports, ["127.0.0.1:49153 → 3000"]);
    let made = s.engine.created();
    assert_eq!(
        (made.len(), &made[0]["HostConfig"]["NetworkMode"]),
        (1, &json!("bridge"))
    );
    assert!(made[0]["HostConfig"].get("Tmpfs").is_none());
    assert!(s.engine.networks_made().is_empty());
}

#[test]
fn a_plan_with_credentials_or_a_mount_over_the_secrets_is_refused_first() {
    let s = setup("plan");
    for (text, says) in [
        (
            r#"{"image": "PINNED", "containerEnv": {"NPM_TOKEN": "abc"}}"#,
            "NPM_TOKEN",
        ),
        (r#"{"image": "PINNED", "remoteEnv": {"A": "ghp_abc"}}"#, "A"),
        (
            r#"{"image": "PINNED", "mounts": ["type=volume,source=v,target=/run/ferris-idea/x"]}"#,
            "/run/ferris-idea/x",
        ),
        (
            r#"{"image": "PINNED", "mounts": ["type=volume,source=v,target=/run"]}"#,
            "a mount at /run",
        ),
    ] {
        let p = workspace(&s.dir, text);
        let e = up(&s.host, &p, Isolation::Container, &private(&[HUB]))
            .unwrap_err()
            .to_string();
        assert!(e.contains(says) && !e.contains("abc"), "{e}");
    }
    assert!(s.engine.seen().is_empty(), "{:?}", s.engine.seen());
}

/// Behaviour 35: a file that asks for more rights is refused by the property's name, and the
/// person's switches do not loosen a workspace under the network lock.
#[test]
fn more_rights_are_refused_by_name_before_anything_is_touched() {
    let s = setup("rights");
    for (more, name) in [
        (r#""capAdd": ["NET_RAW"]"#, "capAdd"),
        (r#""capAdd": ["MKNOD"]"#, "capAdd"),
        (r#""privileged": true"#, "privileged"),
        (r#""runArgs": ["--cap-add=NET_ADMIN"]"#, "runArgs"),
        (r#""runArgs": ["--device=/dev/kvm"]"#, "runArgs"),
        (r#""securityOpt": ["seccomp=unconfined"]"#, "securityOpt"),
    ] {
        let p = workspace(&s.dir, &format!(r#"{{"image": "PINNED", {more}}}"#));
        let e = up(&s.host, &p, Isolation::Container, &private(&[HUB])).unwrap_err();
        assert!(
            matches!(&e, UpError::Refused(r) if r.len() == 1 && r[0].property == name),
            "{more}: {e}"
        );
    }
    for (debugger, sudo, says) in [
        (true, false, "SYS_PTRACE"),
        (false, true, "no-new-privileges"),
    ] {
        let p = workspace(&s.dir, FILE).with_switches(Switches { debugger, sudo });
        let e = up(&s.host, &p, Isolation::Container, &private(&[HUB]))
            .unwrap_err()
            .to_string();
        assert!(e.contains(says), "{e}");
    }
    assert!(s.engine.seen().is_empty(), "{:?}", s.engine.seen());
}

/// Behaviour 36: what a tag names can change, so an image without a whole digest never starts,
/// whatever the allowlist and the engine have.
#[test]
fn an_image_without_a_digest_is_refused_before_anything_is_touched() {
    let s = setup("tag");
    for image in [
        "alpine",
        "alpine:3",
        "alpine@sha256:abcdefabcdefabcdefabcdefabcdefab",
    ] {
        s.engine.has_image(image);
        let p = workspace(&s.dir, &format!(r#"{{"image": "{image}"}}"#));
        let e = up(&s.host, &p, Isolation::Container, &private(&[HUB]))
            .unwrap_err()
            .to_string();
        assert!(e.contains("not pinned by its digest"), "{image}: {e}");
    }
    assert!(s.engine.seen().is_empty(), "{:?}", s.engine.seen());
}

/// AK-19: images come only from listed registries, or are there already by digest.
#[test]
fn images_come_only_from_listed_registries() {
    let s = setup("reg");
    let try_with = |image: &str, list: &[(&str, u16)]| {
        let p = workspace(&s.dir, &format!(r#"{{"image": "{image}"}}"#));
        up(&s.host, &p, Isolation::Container, &private(list)).map_err(|e| e.to_string())
    };
    let e = try_with("PINNED", &[]).unwrap_err();
    assert!(
        e.contains("add \"registry-1.docker.io:443\" to workspaces.egress_allow"),
        "{e}"
    );
    let e = try_with(&pinned("quay.io:5000/a/b"), &[HUB, ("quay.io", 443)]).unwrap_err();
    assert!(e.contains("\"quay.io:5000\""), "{e}");
    let e = try_with(&pinned("INTERNAL/b"), &[HUB]).unwrap_err();
    assert!(e.contains("\"INTERNAL:443\""), "{e}");
    nothing_left(&s, "refused");
    let here = pinned("quay.io/a/b");
    assert!(try_with(&here, &[]).is_err());
    s.engine.has_image(&here);
    let pulls = || {
        let seen = s.engine.seen();
        seen.iter().filter(|r| r.contains("fromImage=quay")).count()
    };
    let before = pulls();
    try_with(&here, &[]).unwrap();
    assert_eq!(pulls(), before);
}

/// Behaviour 36: under the network lock a build or a feature is refused before anything is created.
#[test]
fn a_build_or_feature_is_refused_under_isolation() {
    let s = setup("nobuild");
    std::fs::write(
        s.dir.join("shop/.devcontainer/Dockerfile"),
        "FROM alpine:3\n",
    )
    .unwrap();
    let node = format!(
        "ghcr.io/devcontainers/features/node:1@sha256:{}",
        "c".repeat(64)
    );
    for (text, features, what) in [
        (
            r#"{"build": {"dockerfile": "Dockerfile"}}"#.to_string(),
            false,
            "a Dockerfile build",
        ),
        (
            format!(r#"{{"image": "PINNED", "features": {{"{node}": {{}}}}}}"#),
            true,
            "features",
        ),
    ] {
        let mut p = workspace(&s.dir, &text);
        if features {
            p = p.with_registries(&["ghcr.io/devcontainers/features".to_owned()]);
        }
        assert!(p.can_start(), "{what}: {:?}", p.refused);
        let e = up(&s.host, &p, Isolation::Container, &private(&[HUB])).unwrap_err();
        assert!(
            matches!(e, UpError::NoBuildUnderIsolation(_)),
            "{what}: {e}"
        );
        let m = e.to_string();
        assert!(
            m.contains("push it to a registry") && m.contains("@sha256:"),
            "{m}"
        );
        assert!(
            !m.contains("isolation") && !m.contains("\"container\""),
            "{m}"
        );
        // Nothing was created: the refusal came before the engine was touched.
        assert!(s.engine.seen().is_empty(), "{what}: {:?}", s.engine.seen());
        nothing_left(&s, what);
    }
    // The same build is fine for a local dev container on the open network.
    let p = workspace(&s.dir, r#"{"build": {"dockerfile": "Dockerfile"}}"#);
    up(&s.host, &p, Isolation::Prefer, &Network::Open).unwrap();
}

/// Behaviour 32: a container kept for inspection is stopped, without its gateway and network.
#[test]
fn a_failing_command_leaves_a_stopped_container() {
    let s = setup("step");
    let p = workspace(
        &s.dir,
        r#"{"image": "PINNED", "postCreateCommand": "exit 3"}"#,
    );
    let e = up(&s.host, &p, Isolation::Container, &private(&[HUB])).unwrap_err();
    assert!(matches!(e, UpError::Step { .. }), "{e}");
    nothing_left(&s, "after the failing command");
    let all = s.host.containers().unwrap();
    assert!(
        all.iter()
            .any(|c| c.name == container_name(&p) && c.state == "exited")
    );
}

/// Behaviour 31: what cannot be removed is said, and does not keep the workspace itself running.
#[test]
fn a_part_that_cannot_be_removed_is_reported() {
    let s = setup("stuck");
    let p = workspace(&s.dir, FILE);
    up(&s.host, &p, Isolation::Container, &private(&[HUB])).unwrap();
    s.engine.misbehave("the gateway cannot be removed");
    let e = down(&s.host, &p).unwrap_err().to_string();
    assert!(e.contains("removal failed"), "{e}");
    assert_eq!(s.engine.running_made(), [format!("{NET}-gateway")]);

    let s = setup("stuck2");
    let p = workspace(&s.dir, &FILE.replace("echo made", "exit 3"));
    s.engine.misbehave("the gateway cannot be removed");
    let e = up(&s.host, &p, Isolation::Container, &private(&[HUB]))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("postCreateCommand") && e.contains("could not be removed: "),
        "{e}"
    );
    assert_eq!(s.engine.running_made(), [format!("{NET}-gateway")]);
}
