//! SPEC-0386 AK-35 (the container's part), behaviours 67d and 67e: what an agent's container is asked for,
//! and every engine answer or setting that ends its start, against the fake Engine API.
#![cfg(unix)]

mod common;

use std::path::PathBuf;

use ferris_idea_containers::DockerHost;
use ferris_idea_containers::devcontainer::agent::{Asked, Made, WORK, start};
use ferris_idea_containers::devcontainer::guard::{Guard, Kept};
use ferris_idea_containers::devcontainer::private::{Private, found, remove};
use ferris_idea_containers::devcontainer::session::{BACKEND, Inner};
use ferris_idea_containers::devcontainer::up::{Isolation, UpError};
use ferris_idea_containers::fake::FakeEngine;
use ferris_idea_netguard::gateway::Egress;
use serde_json::{Value, json};

const AGENT: &str = "agent7k3x9q2m";
const TREE: &str = ".ferris-idea/worktrees/imitated-1";

struct Setup {
    engine: FakeEngine,
    host: DockerHost,
    dir: PathBuf,
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn setup(tag: &str) -> Setup {
    let dir = PathBuf::from(format!("/tmp/ida-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("shop").join(TREE)).unwrap();
    common::own(&dir.join("shop").join(TREE));
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    engine.workspaces();
    engine.offer_runtime("runsc");
    let host = DockerHost::Unix(engine.socket.clone());
    Setup { engine, host, dir }
}

fn image(name: &str, c: &str) -> String {
    format!("ghcr.io/acme/{name}@sha256:{}", c.repeat(64))
}

fn hosts() -> Vec<Egress> {
    let host = "docs.example".to_owned();
    vec![Egress { host, port: 443 }]
}

/// The session of an agent's size.
fn inner() -> Inner {
    Inner {
        vcpus: 1,
        memory_mib: 1024,
        ..common::inner()
    }
}

fn asked(s: &Setup) -> Asked {
    Asked {
        image: image("agent", "c"),
        project: s.dir.join("shop"),
        place: "/workspaces/shop".into(),
        worktree: "imitated-1".into(),
    }
}

fn go(s: &Setup, asked: &Asked, inner: Inner) -> Result<Made, UpError> {
    let gateway = image("ide", "a");
    let private = Private::for_agent(AGENT, hosts(), Some(&gateway), inner)?;
    start(&s.host, &private, asked, Isolation::Gvisor, &|_| Ok(()))
}

/// Nothing of the agent is on the engine.
fn assert_clean(s: &Setup, why: &str) {
    assert!(s.engine.running_made().is_empty(), "{why}");
    assert!(s.engine.volumes_made().is_empty(), "{why}");
    let networks = s.engine.networks_made();
    assert!(!networks.iter().any(|n| n.contains(AGENT)), "{why}");
}

/// 67d, 67e: the request holds exactly the user, limits, mounts and settings decided for an agent.
#[test]
fn the_request_has_its_one_fixed_form() {
    for rootless in [false, true] {
        let s = setup(if rootless { "less" } else { "root" });
        let inner = inner();
        let (uid, gid) = if rootless { (0, 0) } else { inner.owner };
        let backend = inner.backend.path().display().to_string();
        let isolation = if rootless {
            s.engine.rootless();
            Isolation::Container
        } else {
            Isolation::Gvisor
        };
        let private = Private::for_agent(AGENT, hosts(), Some(&image("ide", "a")), inner).unwrap();
        let made = start(&s.host, &private, &asked(&s), isolation, &|_| Ok(())).unwrap();
        assert_eq!(made.user, format!("{uid}:{gid}"));

        let mut body = s.engine.created()[1].clone();
        let env = body["Env"].take();
        let env: Vec<&str> = env
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(
            env.len(),
            7,
            "the proxy and the home, nothing else: {env:?}"
        );
        assert!(env.iter().all(|e| *e == "HOME=/home/ferris-idea"
            || (e.to_ascii_lowercase().contains("_proxy=http://172.20.0.")
                && e.ends_with(":3128"))));
        let network = format!("ferris-ws-{AGENT}");
        let project = s.dir.join("shop").display().to_string();
        assert_eq!(
            body,
            json!({
                "Image": image("agent", "c"),
                "Env": null,
                "WorkingDir": "/",
                "User": made.user,
                "Entrypoint": ["/bin/sh", "-c", "trap 'exit 0' TERM; sleep 43200 & wait $!"],
                "Cmd": [],
                "Labels": {
                    "dev.ferris-idea.workspace": AGENT,
                    "dev.ferris-idea.server": common::SERVER,
                },
                "NetworkingConfig": {"EndpointsConfig": {&network: {}}},
                "HostConfig": {
                    "Mounts": [
                        {"Type": "bind", "Source": project, "Target": "/workspaces/shop", "ReadOnly": true},
                        {"Type": "volume", "Source": format!("ferris-idea-agent-{AGENT}-work"),
                            "Target": WORK, "VolumeOptions": {"NoCopy": true, "Subpath": TREE}},
                        {"Type": "bind", "Source": backend, "Target": BACKEND, "ReadOnly": true},
                    ],
                    "Tmpfs": {
                        "/home/ferris-idea": format!(
                            "rw,nosuid,nodev,noexec,size=268435456,mode=700,uid={uid},gid={gid}"),
                        "/tmp": "rw,nosuid,nodev,noexec,size=268435456,mode=1777",
                    },
                    "ReadonlyRootfs": true,
                    "Init": true,
                    "Privileged": false,
                    "CapDrop": ["ALL"],
                    "SecurityOpt": ["no-new-privileges:true"],
                    "Devices": [],
                    "PidsLimit": 4096,
                    "Memory": 1_u64 << 30,
                    "MemorySwap": 1_u64 << 30,
                    "NanoCpus": 1_000_000_000_u64,
                    "Runtime": made.runtime,
                    "NetworkMode": network,
                    "PortBindings": {},
                    "ExtraHosts": [],
                    "PidMode": "",
                    "UTSMode": "",
                    "UsernsMode": "",
                    "IpcMode": "private",
                    "CgroupnsMode": "private",
                },
            })
        );
        let volumes = s.engine.bodies();
        let volume = volumes.iter().find(|b| b.contains("DriverOpts")).unwrap();
        let volume: Value = serde_json::from_str(volume).unwrap();
        assert_eq!(
            volume["DriverOpts"],
            json!({"type": "none", "o": "bind", "device": project})
        );

        // Its gateway has the agent's hosts only, and a look at the running agent finds it sound.
        assert!(
            s.engine.created()[0]["Cmd"]
                .to_string()
                .contains("docs.example:443")
        );
        let guard = Guard::new(
            s.host.clone(),
            AGENT,
            &made.container,
            hosts(),
            &image("ide", "a"),
        );
        let guard = guard.unwrap();
        assert!(guard.check().is_err(), "it is no workspace");
        let guard = guard.for_agent();
        assert_eq!(guard.keep().unwrap(), Kept::Sound);
        for fault in ["the workspace has raw sockets", "the image can be written"] {
            s.engine.misbehave(fault);
            assert!(guard.check().is_err(), "{fault}");
        }
        s.engine.misbehave("");

        // The probe is gone from the worktree, and at the end the agent from the engine.
        let left = std::fs::read_dir(s.dir.join("shop").join(TREE)).unwrap();
        assert_eq!(left.count(), 0);
        assert_eq!(found(&s.host, common::SERVER).unwrap(), [AGENT]);
        remove(&s.host, AGENT).unwrap();
        assert_clean(&s, "removed");
        assert!(found(&s.host, common::SERVER).unwrap().is_empty());
        assert!(
            s.dir.join("shop").join(TREE).is_dir(),
            "what the volume showed stays"
        );
    }
}

/// 67d, 67e: an answer of the engine that differs ends the start, and nothing of it stays.
#[test]
fn a_wrong_answer_ends_the_start() {
    let s = setup("wrong");
    let mut missed = Vec::new();
    for (fault, says) in [
        ("the workspace has raw sockets", "added capability CHOWN"),
        (
            "a right appears with the start",
            "added capability NET_ADMIN",
        ),
        ("the image can be written", "image it can write"),
        ("the whole volume is mounted", "another list of mounts"),
        (
            "the memory folders are left out",
            "another folder in memory",
        ),
        ("the volume shows another folder", "another volume"),
        ("a volume of somebody else is mounted", "which has a name"),
        ("the image has a volume of its own", "another volume"),
        ("the engine's socket is mounted", "which nobody planned"),
        ("the backend is writable", "another mount at"),
        ("the workspace runs in another runtime", "another Runtime"),
        ("the workspace is on a second network", "another network"),
        ("no limit holds", "does not enforce the limit"),
        ("the backend is another version", "0.0.1"),
        ("the probe is a link", "does not arrive"),
        ("the probe is elsewhere", "does not arrive"),
        ("the workspace does not start", "OCI runtime"),
    ] {
        s.engine.misbehave(fault);
        match go(&s, &asked(&s), inner()) {
            Ok(_) => missed.push(format!("started although {fault}")),
            Err(e) if !e.to_string().contains(says) => missed.push(format!("{fault}: {e}")),
            Err(_) => assert_clean(&s, fault),
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
    s.engine.misbehave("");
    go(&s, &asked(&s), inner()).unwrap();
}

/// 67c, 67d, 67e: what is refused before the engine is asked to make anything.
#[test]
fn what_cannot_hold_makes_nothing() {
    let s = setup("before");
    let good = asked(&s);
    let shop = s.dir.join("shop");
    std::os::unix::fs::symlink("/etc", shop.join(".ferris-idea/worktrees/away")).unwrap();
    std::fs::write(shop.join(".ferris-idea/worktrees/file"), "").unwrap();
    let with = |f: &dyn Fn(&mut Asked)| {
        let mut a = good.clone();
        f(&mut a);
        a
    };
    for (what, bad) in [
        ("tag", with(&|a| a.image = "ghcr.io/acme/agent:1".into())),
        ("volume", with(&|a| a.image = image("with-volume", "c"))),
        ("link", with(&|a| a.worktree = "away".into())),
        ("file", with(&|a| a.worktree = "file".into())),
        ("missing", with(&|a| a.worktree = "none".into())),
        ("above", with(&|a| a.worktree = "../..".into())),
        ("empty", with(&|a| a.worktree = String::new())),
        ("work", with(&|a| a.place = "/agent/work/shop".into())),
        ("over work", with(&|a| a.place = "/agent".into())),
        ("over all", with(&|a| a.place = "/".into())),
        (
            "over the backend",
            with(&|a| a.place = "/run/ferris-idea".into()),
        ),
        ("up", with(&|a| a.place = "/workspaces/../run".into())),
    ] {
        assert!(go(&s, &bad, inner()).is_err(), "{what}");
        assert!(s.engine.created().is_empty(), "{what}");
        assert!(s.engine.networks_made().is_empty(), "{what}");
    }
    let small = Inner {
        memory_mib: 128,
        ..inner()
    };
    assert!(go(&s, &good, small).is_err());
    let root = Inner {
        owner: (0, 0),
        ..inner()
    };
    assert!(go(&s, &good, root).is_err());
    for fault in [
        "the engine is old",
        "the engine knows no folder of a volume",
    ] {
        s.engine.misbehave(fault);
        assert!(go(&s, &good, inner()).is_err(), "{fault}");
    }
    s.engine.misbehave("");
    let workspace = Private::new(
        AGENT,
        hosts(),
        Some(&image("ide", "a")),
        Default::default(),
        inner(),
    );
    let refused = start(
        &s.host,
        &workspace.unwrap(),
        &good,
        Isolation::Gvisor,
        &|_| Ok(()),
    );
    assert!(refused.is_err(), "the settings of a workspace");
    assert!(s.engine.created().is_empty() && s.engine.volumes_made().is_empty());
}
