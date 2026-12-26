//! SPEC-0387 AK-16, AK-18 against the fake engine: what is accepted of a running workspace, a gateway
//! that ended, and a port that is reached through a program in the gateway's container.
#![cfg(unix)]

mod common;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use ferris_idea_containers::devcontainer::guard::{Guard, Kept, PortError, Ports};
use ferris_idea_containers::devcontainer::plan;
use ferris_idea_containers::devcontainer::private::{Network, Private};
use ferris_idea_containers::devcontainer::up::{Isolation, up};
use ferris_idea_containers::devcontainer::usage;
use ferris_idea_containers::fake::FakeEngine;
use ferris_idea_containers::{ContainerAction, DockerHost};
use ferris_idea_netguard::SecretFiles;
use ferris_idea_netguard::connect::MOST;
use ferris_idea_netguard::gateway::Egress;

const WS: &str = "k3x9q2m7ab";
const PROGRAM: &str = "/usr/bin/ferris-idea-serve";

struct Setup {
    engine: FakeEngine,
    host: DockerHost,
    dir: PathBuf,
    container: String,
    gateway: String,
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn image(c: &str) -> String {
    format!("ghcr.io/acme/ide@sha256:{}", c.repeat(64))
}

fn egress(host: &str) -> Vec<Egress> {
    let host = host.to_owned();
    vec![Egress { host, port: 443 }]
}

fn setup(tag: &str) -> Setup {
    let dir = PathBuf::from(format!("/tmp/idg-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("shop/.devcontainer")).unwrap();
    common::own(&dir.join("shop"));
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    engine.workspaces();
    let host = DockerHost::Unix(engine.socket.clone());
    let own = format!("alpine@sha256:{}", "b".repeat(64));
    engine.has_image(&own);
    let file = dir.join("shop/.devcontainer/devcontainer.json");
    std::fs::write(&file, format!(r#"{{"image": "{own}"}}"#)).unwrap();
    let p = plan(&dir.join("shop"), &file).unwrap();
    let private = Private::new(
        WS,
        egress("crates.io"),
        Some(&image("a")),
        SecretFiles::default(),
        common::inner(),
    )
    .unwrap();
    let started = up(&host, &p, Isolation::Container, &Network::Private(private)).unwrap();
    let gateway = started.private_network.unwrap().gateway;
    let container = started.container;
    Setup {
        engine,
        host,
        dir,
        container,
        gateway,
    }
}

impl Setup {
    fn guard(&self) -> Guard {
        self.guard_with(egress("crates.io"), &image("a"))
    }

    fn guard_with(&self, egress: Vec<Egress>, image: &str) -> Guard {
        Guard::new(self.host.clone(), WS, &self.container, egress, image).unwrap()
    }

    /// Runs `script` for the gateway's program from now on.
    fn program(&self, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        let file = self.dir.join("program");
        std::fs::write(&file, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700)).unwrap();
        self.engine.run_locally(PROGRAM, file.to_str().unwrap());
    }
}

/// AK-16: a sound workspace is accepted; every other answer, and none, is not.
#[test]
fn only_a_workspace_as_it_was_made_is_accepted() {
    let s = setup("check");
    let guard = s.guard();
    guard.check().unwrap();
    assert_eq!(guard.keep().unwrap(), Kept::Sound);
    for (fault, says) in [
        ("the workspace is on a second network", "another network"),
        ("the workspace publishes a port", "publishes a port"),
        ("the workspace has raw sockets", "NET_RAW"),
        ("a right appears with the start", "NET_ADMIN"),
        ("the network is not internal", "not internal"),
        ("the host has an address", "reach the host"),
        ("a stranger is in the network", "foreign member"),
        ("the gateway has more rights", "rights or mounts"),
        ("the gateway has another address", "another address"),
    ] {
        s.engine.misbehave(fault);
        for refused in [guard.check().unwrap_err(), guard.keep().unwrap_err()] {
            assert!(refused.to_string().contains(says), "{fault}: {refused}");
        }
    }
    s.engine.misbehave("");
    guard.check().unwrap();

    // The configuration has changed since.
    let other = "other entries than the configuration";
    for changed in [
        s.guard_with(egress("pypi.org"), &image("a")),
        s.guard_with(vec![], &image("a")),
        s.guard_with(egress("crates.io"), &image("c")),
    ] {
        let refused = changed.check().unwrap_err().to_string();
        assert!(refused.contains(other), "{refused}");
    }

    s.host.act(&s.container, ContainerAction::Stop).unwrap();
    assert!(guard.keep().is_err(), "its container does not run");
    drop(std::fs::remove_file(&s.engine.socket));
    assert!(guard.check().is_err(), "the engine is silent");
}

/// AK-16: the same gateway is started again, and only with its old address is it accepted.
#[test]
fn a_gateway_that_ended_is_started_again_or_the_workspace_has_to_stop() {
    let s = setup("again");
    let guard = s.guard();
    let made = s.engine.created().len();
    s.host.act(&s.gateway, ContainerAction::Stop).unwrap();
    assert!(
        guard
            .check()
            .unwrap_err()
            .to_string()
            .contains("not running")
    );
    assert_eq!(guard.keep().unwrap(), Kept::StartedAgain);
    assert_eq!(guard.keep().unwrap(), Kept::Sound);
    assert_eq!(s.engine.created().len(), made, "no new container");

    s.host.act(&s.gateway, ContainerAction::Stop).unwrap();
    s.engine.misbehave("the gateway has another address");
    let refused = guard.keep().unwrap_err().to_string();
    assert!(refused.contains("another address"), "{refused}");
    s.engine.misbehave("");

    s.host.act(&s.gateway, ContainerAction::Remove).unwrap();
    assert!(guard.keep().is_err(), "a gateway that is gone");
    assert_eq!(s.engine.created().len(), made, "none is made in its place");
}

/// AK-18: the bytes of a port come through the gateway's container, for the address the engine
/// names, and nothing is published.
#[test]
fn a_port_is_reached_through_the_gateway() {
    let s = setup("port");
    let asked = s.dir.join("asked");
    s.program(&format!(
        "echo \"$*\" > {}\necho connected\nexec cat",
        asked.display()
    ));
    let ports = Ports::new(s.guard());
    let mut c = ports.connect(3000).unwrap();
    c.writer.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
    drop(c.writer);
    let mut back = Vec::new();
    c.reader.read_to_end(&mut back).unwrap();
    assert_eq!(back, b"GET / HTTP/1.1\r\n\r\n");
    assert_eq!(
        read(&asked),
        "gateway --within 172.20.0.0/16 --to 172.20.0.3 --connect 3000\n"
    );
    let bodies = s.engine.bodies().join("\n");
    assert!(!bodies.contains("HostPort"), "{bodies}");

    // A workspace that is not as it was made any more gives no connection.
    s.engine.misbehave("the workspace is on a second network");
    assert!(matches!(ports.connect(3000), Err(PortError::Unsound(_))));
}

/// Only the line that says so is a connection, and a workspace has a limited number of them.
#[test]
fn what_does_not_connect_is_no_connection() {
    let s = setup("none");
    let ports = Ports::new(s.guard());
    s.program("echo 'error: refused' >&2; exit 1");
    match ports.connect(3000).map(|_| ()) {
        Err(PortError::Silent(3000, why)) => assert_eq!(why, "error: refused"),
        other => panic!("{other:?}"),
    }
    s.program("echo 'usage: something else'");
    assert!(matches!(
        ports.connect(3000),
        Err(PortError::Silent(3000, _))
    ));

    s.program("echo connected\nexec cat");
    let mut open: Vec<_> = (0..MOST).map(|_| ports.connect(3000).unwrap()).collect();
    assert!(matches!(ports.connect(3000), Err(PortError::Busy)));
    open.pop();
    ports.connect(3000).unwrap();
}

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap()
}

/// SPEC-0386 AK-27: on either way of looking a backend that uses 7 s a minute by itself is no work, and
/// a build of short programs beside it is; what the engine cannot say is not made up.
#[test]
fn whose_processor_time_it_is_does_not_depend_on_the_backend() {
    let s = setup("usage");
    let look = |gvisor| usage::look(&s.host, &s.container, gvisor);
    // The backend, a way into it, a shell whose children end, and one whose parent ended.
    let used = |minute: u64, busy: u64| {
        let (ours, work) = (7_000 * minute, 2_000 * busy);
        let list = [
            (11, 0, ours, ours),
            (12, 0, 100, 100),
            (20, 11, 0, work),
            (21, 1, 500, 500),
        ];
        s.engine.used_by(ours + work, &list);
    };
    for gvisor in [true, false] {
        used(1, 1);
        let one = look(gvisor).unwrap();
        used(2, 1);
        let two = look(gvisor).unwrap();
        assert_eq!(two.work_since(&one), 0, "gVisor {gvisor}");
        used(3, 2);
        let three = look(gvisor).unwrap();
        assert_eq!(three.work_since(&two), 2_000, "gVisor {gvisor}");
    }
    s.engine.misbehave("the sandbox gives no list");
    assert_eq!(look(true), None);
    s.engine.misbehave("the host has no ps");
    let whole = look(false).unwrap();
    used(4, 2);
    assert_eq!(look(false).unwrap().work_since(&whole), 7_000);
}
