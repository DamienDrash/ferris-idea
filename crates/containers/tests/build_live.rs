//! SPEC-0387 AK-20 (behaviour 36b) on a real engine: a web IDE workspace whose image is built inside
//! its own lock. The build steps write down what they could do; the started workspace shows it.
//!
//! Runs only with the variables of `workspace_live.rs` (`FERRIS_IDEA_TEST_WORKSPACE_ENGINE`, …) and
//! `FERRIS_IDEA_TEST_BUILDER_IMAGE`: the builder's image by digest. It fetches from Docker Hub and
//! Alpine's package server.
#![cfg(unix)]

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use ferris_idea_containers::devcontainer::private::{Network, Private};
use ferris_idea_containers::devcontainer::session::Inner;
use ferris_idea_containers::devcontainer::up::{Isolation, Started, UpError, down, up};
use ferris_idea_containers::devcontainer::{Plan, plan};
use ferris_idea_containers::{DockerHost, ExecOptions};
use ferris_idea_netguard::SecretFiles;
use ferris_idea_netguard::gateway::Egress;

/// Where Docker Hub sends a client, and the packages of the first build.
const HOSTS: [&str; 8] = [
    "index.docker.io",
    "registry-1.docker.io",
    "auth.docker.io",
    "production.cloudflare.docker.com",
    "production.cloudfront.docker.com",
    "docker-images-prod.6aa30f8b08e16409b46e0173d6de2f56.r2.cloudflarestorage.com",
    "dl-cdn.alpinelinux.org",
    "cdn.alpinelinux.org",
];
const VALUE: &str = "not-a-real-secret-0815";

fn var(name: &str) -> String {
    std::env::var(format!("FERRIS_IDEA_TEST_{name}")).unwrap()
}

/// Starts workspace `ws` from `dockerfile`, with `IMAGE` in it as the finished image.
fn attempt(host: &DockerHost, ws: &str, dockerfile: &str) -> (Plan, Result<Started, UpError>) {
    let project = Path::new(&var("PROJECTS")).join(ws);
    std::fs::create_dir_all(project.join(".devcontainer")).unwrap();
    let text = dockerfile.replace("IMAGE", &var("WORKSPACE_IMAGE"));
    std::fs::write(project.join(".devcontainer/Dockerfile"), text).unwrap();
    std::fs::write(project.join(".devcontainer/file"), "from the context\n").unwrap();
    let file = project.join(".devcontainer/devcontainer.json");
    std::fs::write(&file, r#"{"build": {"dockerfile": "Dockerfile"}}"#).unwrap();
    let p = plan(&project, &file).unwrap();
    let egress = HOSTS.map(|h| Egress {
        host: h.into(),
        port: 443,
    });
    let mut secrets = SecretFiles::default();
    secrets.add("npmrc", VALUE.into()).unwrap();
    let inner = Inner {
        vcpus: 1,
        memory_mib: 1024,
        ..common::inner_in(Path::new(&var("PROJECTS")))
    };
    let gateway = var("GATEWAY_IMAGE");
    let private = Private::new(ws, egress.to_vec(), Some(&gateway), secrets, inner)
        .and_then(|p| p.with_builder(&var("BUILDER_IMAGE")))
        .unwrap();
    let isolation = match std::env::var("FERRIS_IDEA_TEST_ISOLATION").as_deref() {
        Ok("gvisor") => Isolation::Gvisor,
        _ => Isolation::Container,
    };
    let since = Instant::now();
    let started = up(host, &p, isolation, &Network::Private(private));
    println!("-- {ws}: {:.0?}", since.elapsed());
    (p, started)
}

fn sh(host: &DockerHost, id: &str, script: &str) -> String {
    let command = ["sh", "-c", script].map(str::to_owned);
    let options = ExecOptions::default();
    host.exec(id, &command, &options, Duration::from_secs(60))
        .unwrap()
        .output
}

/// A Dockerfile's steps with what they could do in `/proof`, and an image far over 20 MB.
const GOOD: &str = r#"FROM IMAGE AS one
COPY file /file
RUN { grep -E 'Cap(Eff|Bnd)|NoNewPrivs' /proc/self/status; \
  python3 -c 'import socket; socket.socket(socket.AF_PACKET, socket.SOCK_RAW, 3)' 2>&1 | tail -1; \
  for a in "1.1.1.1 443" "169.254.169.254 80" "172.17.0.1 22"; do nc -v -z -w 3 $a 2>&1; done; \
  ls /run/ferris-idea 2>&1; env | grep -c SECRET; } > /proof; true
RUN apk add --no-cache tree
FROM IMAGE
COPY --from=one /file /proof /
RUN dd if=/dev/urandom of=/large bs=1M count=64 2>/dev/null; sha256sum /large > /large.sum
RUN adduser -D dev
USER dev
"#;

#[test]
fn an_image_is_built_inside_the_workspaces_lock() {
    if std::env::var_os("FERRIS_IDEA_TEST_WORKSPACE_ENGINE").is_none()
        || std::env::var_os("FERRIS_IDEA_TEST_BUILDER_IMAGE").is_none()
    {
        eprintln!(
            "SKIPPED, nothing was measured: FERRIS_IDEA_TEST_WORKSPACE_ENGINE and \
             FERRIS_IDEA_TEST_BUILDER_IMAGE are not both set"
        );
        return;
    }
    let host = DockerHost::Unix(var("WORKSPACE_ENGINE").into());
    let left = |ws: &str| {
        let containers = host.containers().unwrap();
        let mut left: Vec<String> = containers.into_iter().map(|c| c.name).collect();
        left.extend(host.images().unwrap().into_iter().flat_map(|i| i.tags));
        left.retain(|n| n.contains(ws));
        left
    };

    let (p, started) = attempt(&host, "buildliveaa", GOOD);
    let started = match started {
        Err(UpError::Build { message, output }) => panic!("{message}\n{output}"),
        other => other.unwrap(),
    };
    println!(
        "built in {:?}, runs in {}",
        started.build_runtime, started.runtime
    );
    let id = started.container.as_str();
    let proof = sh(&host, id, "cat /proof");
    println!("{proof}");
    assert!(proof.contains("CapBnd:\t00000000000000fb"), "{proof}");
    assert!(proof.contains("NoNewPrivs:\t1"), "{proof}");
    assert!(proof.contains("not permitted"), "a raw socket: {proof}");
    assert_eq!(proof.matches("nreachable").count(), 3, "{proof}");
    assert!(
        proof.contains("No such file") && proof.ends_with("0\n"),
        "{proof}"
    );
    assert_eq!(sh(&host, id, "cat /file"), "from the context\n");
    assert_eq!(sh(&host, id, "sha256sum -c /large.sum"), "/large: OK\n");
    assert_eq!(sh(&host, id, "grep -c ^dev: /etc/passwd"), "1\n");
    assert_eq!(
        left("buildliveaa").len(),
        2,
        "image and gateway: {:?}",
        left("buildliveaa")
    );
    assert!(down(&host, &p).unwrap());
    assert_eq!(left("buildliveaa"), Vec::<String>::new());

    // A process a step leaves behind changes the result while the builder writes it. The builder ends
    // the step's process group, so it needs a moment to leave that.
    let (_, e) = attempt(
        &host,
        "buildlivebb",
        "FROM IMAGE\nRUN dd if=/dev/urandom of=/large bs=1M count=64 2>/dev/null\n\
         RUN (setsid sh -c 'while :; do [ -s /kaniko/out/image.tar ] && \
         printf X | dd of=/kaniko/out/image.tar bs=1 seek=600 conv=notrunc; done' \
         >/dev/null 2>&1 </dev/null &); sleep 1\n",
    );
    let e = e.unwrap_err().to_string();
    println!("a changed result: {e}");
    assert!(e.contains("result was refused"), "{e}");
    assert_eq!(left("buildlivebb"), Vec::<String>::new());

    // A base image from a host nobody listed, a failing step, and one that wants too much memory.
    for (ws, text, says) in [
        (
            "buildlivecc",
            "FROM quay.io/libpod/alpine:latest\nRUN true\n",
            "quay.io",
        ),
        (
            "buildlivedd",
            "FROM IMAGE\nRUN echo said-this; exit 7\n",
            "said-this",
        ),
        (
            "buildliveee",
            "FROM IMAGE\nRUN python3 -c 'b=[bytearray(b\"x\"*10485760) for i in range(300)]'\n",
            "",
        ),
    ] {
        let Err(UpError::Build { message, output }) = attempt(&host, ws, text).1 else {
            panic!("{ws}: the build failed")
        };
        let lines: Vec<&str> = output.lines().rev().take(3).collect();
        println!("{message}\n   {lines:#?}");
        assert!(
            output.contains(says) && !output.contains('\u{1b}'),
            "{output}"
        );
        if says.is_empty() {
            assert!(message.contains("workspaces.memory_mib"), "{message}");
        }
        assert_eq!(left(ws), Vec::<String>::new());
    }
}
