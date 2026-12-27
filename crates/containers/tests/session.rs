//! SPEC-0386 AK-20 (the container's part) and AK-21: what the start adds for the session inside
//! the workspace, and every engine answer or setting that ends it, against the fake Engine API.
#![cfg(unix)]

mod common;

use std::path::PathBuf;

use ferris_idea_containers::DockerHost;
use ferris_idea_containers::devcontainer::private::{Network, Private};
use ferris_idea_containers::devcontainer::session::{BACKEND, Backend, Ended, Inner, ended};
use ferris_idea_containers::devcontainer::up::{Isolation, Started, UpError, up};
use ferris_idea_containers::devcontainer::{PIDS_LIMIT, plan};
use ferris_idea_containers::fake::FakeEngine;
use ferris_idea_netguard::SecretFiles;
use serde_json::{Value, json};

struct Setup {
    engine: FakeEngine,
    dir: PathBuf,
    isolation: Isolation,
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn setup(tag: &str) -> Setup {
    let dir = PathBuf::from(format!("/tmp/ids-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("shop/.devcontainer")).unwrap();
    common::own(&dir.join("shop"));
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    engine.workspaces();
    engine.offer_runtime("runsc");
    engine.has_image(&image());
    Setup {
        engine,
        dir,
        isolation: Isolation::Gvisor,
    }
}

fn image() -> String {
    format!("alpine@sha256:{}", "b".repeat(64))
}

/// Starts a project whose file has `more` after its image.
fn start(s: &Setup, more: &str, inner: Inner) -> Result<Started, UpError> {
    let file = s.dir.join("shop/.devcontainer/devcontainer.json");
    std::fs::write(&file, format!(r#"{{"image": "{}"{more}}}"#, image())).unwrap();
    let p = plan(&s.dir.join("shop"), &file).unwrap();
    let gateway = format!("ghcr.io/acme/ide@sha256:{}", "a".repeat(64));
    let mut secrets = SecretFiles::default();
    secrets.add("npmrc", b"not-a-real-secret".to_vec()).unwrap();
    let private = Private::new("k3x9q2m7ab", vec![], Some(&gateway), secrets, inner)?;
    let host = DockerHost::Unix(s.engine.socket.clone());
    up(&host, &p, s.isolation, &Network::Private(private))
}

/// The bodies of the execs, oldest first.
fn execs(s: &Setup) -> Vec<Value> {
    let bodies = s.engine.bodies().into_iter();
    let all = bodies.map(|b| serde_json::from_str::<Value>(&b).unwrap());
    all.filter(|b| b["Cmd"].is_array() && b["Image"].is_null())
        .collect()
}

/// AK-21, for an engine as root with gVisor, and a rootless one with isolation `container`, which
/// runs in the engine's default runtime although gVisor is offered too (behaviour 8).
#[test]
fn the_request_holds_the_backend_the_size_and_the_servers_user() {
    for rootless in [false, true] {
        let mut s = setup(if rootless { "less" } else { "root" });
        let runtime = if rootless { "runc" } else { "runsc" };
        if rootless {
            s.engine.rootless();
            s.isolation = Isolation::Container;
        }
        let inner = common::inner();
        let user = match rootless {
            true => "0:0".to_owned(),
            false => format!("{}:{}", inner.owner.0, inner.owner.1),
        };
        let backend = inner.backend.path().display().to_string();
        let more = r#", "remoteUser": "dev", "containerUser": "dev",
            "containerEnv": {"HOME": "/elsewhere"}, "postCreateCommand": "echo made""#;
        let started = start(&s, more, inner).unwrap();
        assert!(started.notes[0].contains("not followed"));
        assert_eq!(started.runtime, runtime);

        let made = s.engine.created();
        let ws = &made[1];
        assert_eq!(ws["User"], user);
        let host = &ws["HostConfig"];
        assert_eq!(host["Memory"], 4096_u64 << 20);
        assert_eq!(host["MemorySwap"], host["Memory"], "swap is off");
        assert_eq!(host["NanoCpus"], 2_000_000_000_u64);
        assert_eq!(host["PidsLimit"], PIDS_LIMIT);
        assert_eq!(host["Runtime"], runtime);
        let first = ws["Entrypoint"][2].as_str().unwrap();
        assert!(first.contains("sleep 43200 &"), "{first}");
        let env = ws["Env"].as_array().unwrap();
        let homes = env
            .iter()
            .filter(|e| e.as_str().unwrap().starts_with("HOME="));
        assert_eq!(homes.collect::<Vec<_>>(), ["HOME=/home/ferris-idea"]);

        // The project and the one file of the server, nothing else of this machine.
        let mounts = host["Mounts"].as_array().unwrap();
        assert_eq!(mounts.len(), 2, "{mounts:?}");
        assert_eq!(
            mounts[1],
            json!({"Type": "bind", "Source": backend, "Target": BACKEND, "ReadOnly": true})
        );
        assert!(!ws.to_string().contains("docker.sock"));

        // Secrets, home, version and probe come before the project's first command.
        let execs = execs(&s);
        let at = |what: &str| {
            execs
                .iter()
                .position(|e| e["Cmd"].to_string().contains(what))
        };
        let order = [
            "head -c",
            "mkdir -m 700",
            "--version",
            "-probe-",
            "echo made",
        ]
        .map(at);
        assert!(
            order.iter().all(Option::is_some) && order.is_sorted(),
            "{order:?}"
        );
        for what in ["--version", "-probe-", "echo made"] {
            assert_eq!(execs[at(what).unwrap()]["User"], user, "{what}");
        }
        assert_eq!(execs[at("mkdir -m 700").unwrap()]["Cmd"][5], user);
        // The probe is gone again.
        assert_eq!(std::fs::read_dir(s.dir.join("shop")).unwrap().count(), 1);
    }
}

/// AK-20, behaviours 8 and 53: gVisor on an engine that is rootless or lacks it starts nothing, makes
/// nothing, and the reason names both set-ups that work; an isolation nobody named starts nothing.
#[test]
fn an_isolation_the_engine_cannot_give_names_the_two_set_ups_that_work() {
    let mut s = setup("modes");
    let refused = |s: &Setup, says: &[&str]| {
        let e = start(s, "", common::inner()).unwrap_err().to_string();
        for part in says {
            assert!(e.contains(part), "{part}: {e}");
        }
        assert!(s.engine.created().is_empty() && s.engine.networks_made().is_empty());
    };
    let both = [
        r#"(1) isolation = "gvisor" with an engine that runs as root"#,
        r#"(2) isolation = "container" with a rootless engine"#,
        "Take (1) when you do not trust",
    ];
    s.isolation = Isolation::Prefer;
    refused(&s, &["needs its isolation named"]);
    s.isolation = Isolation::Gvisor;
    s.engine.rootless();
    refused(
        &s,
        &[&["on a rootless engine, which this one is"], &both[..]].concat(),
    );

    s.isolation = Isolation::Container;
    assert_eq!(start(&s, "", common::inner()).unwrap().runtime, "runc");
    s.engine.misbehave("the workspace runs in another runtime");
    let e = start(&s, "", common::inner()).unwrap_err().to_string();
    assert!(e.contains("another Runtime"), "{e}");
}

/// AK-20: an engine answer that is not as planned ends the start, before any command of the
/// project, and nothing is left.
#[test]
fn a_wrong_answer_about_the_session_ends_the_start() {
    let s = setup("wrong");
    let mut missed = Vec::new();
    for (fault, says) in [
        ("the workspace runs in another runtime", "another Runtime"),
        ("the size was left out", "another MemorySwap"),
        ("the backend is writable", "another mount at"),
        ("the engine's socket is mounted", "which nobody planned"),
        ("a volume of somebody else is mounted", "which has a name"),
        ("no limit holds", "does not enforce the limit of its memory"),
        (
            "the processes are not limited",
            "limit of its number of processes",
        ),
        (
            "the processor is not limited",
            "limit of its processor time",
        ),
        ("the home is open", "home folder could not be made"),
        ("the backend is another version", "0.0.1"),
        ("the backend does not run", "C library"),
        (
            "the probe is a link",
            "does not belong to the server's user",
        ),
        (
            "the probe is elsewhere",
            "does not belong to the server's user",
        ),
    ] {
        s.engine.misbehave(fault);
        let e = start(&s, r#", "postCreateCommand": "echo made""#, common::inner());
        match e {
            Ok(_) => missed.push(format!("started although {fault}")),
            Err(e) if !e.to_string().contains(says) => missed.push(format!("{fault}: {e}")),
            Err(_) => assert!(s.engine.running_made().is_empty(), "{fault}"),
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
    assert!(
        !execs(&s)
            .iter()
            .any(|e| e["Cmd"].to_string().contains("echo made"))
    );
    // Asked for in vain: no secret is written where the limits do not hold.
    let before = s.engine.secrets().len();
    s.engine.misbehave("no limit holds");
    assert!(start(&s, "", common::inner()).is_err());
    assert_eq!(s.engine.secrets().len(), before);
    for fault in ["", "the image has a volume of its own"] {
        s.engine.misbehave(fault);
        start(&s, "", common::inner()).unwrap();
    }
}

/// AK-20: what is refused before any request that makes something.
#[test]
fn a_session_that_cannot_hold_is_refused_before_anything_is_made() {
    let s = setup("before");
    let refused = |more: &str, inner: Inner, says: &str| {
        let e = start(&s, more, inner).unwrap_err().to_string();
        assert!(e.contains(says), "{says}: {e}");
        assert!(s.engine.created().is_empty() && s.engine.networks_made().is_empty());
    };
    let with = |change: fn(&mut Inner)| {
        let mut inner = common::inner();
        change(&mut inner);
        inner
    };
    refused("", with(|i| i.owner = (0, 0)), "runs as root");
    for change in [
        |i: &mut Inner| i.vcpus = 0,
        |i: &mut Inner| i.vcpus = 65,
        |i: &mut Inner| i.memory_mib = 511,
        |i: &mut Inner| i.max_hours = 0,
    ] {
        refused("", with(change), "out of range");
    }
    refused(
        r#", "overrideCommand": false"#,
        common::inner(),
        "overrideCommand",
    );
    for at in ["/home", "/home/ferris-idea", "/home/ferris-idea/.cache"] {
        let more = format!(r#", "mounts": ["source=c,target={at},type=volume"]"#);
        refused(&more, common::inner(), "home folder");
    }
    // SPEC-0386 behaviour 53: any project could name the volume of another one, or of another application.
    for mount in [
        r#""type=volume,source=other-app-data,target=/other""#,
        r#"{"type": "volume", "source": "other-app-data", "target": "/other"}"#,
        r#""type=volume,source=other-app-data,target=/other,readonly""#,
    ] {
        let more = format!(r#", "mounts": [{mount}]"#);
        refused(
            &more,
            common::inner(),
            "the volume other-app-data at /other",
        );
    }
    let whole = r#", "workspaceMount": "source=other-app-data,target=/w,type=volume",
        "workspaceFolder": "/w""#;
    refused(whole, common::inner(), "must bind a folder of the project");
    let part = r#", "workspaceMount": "source=${localWorkspaceFolder}/.devcontainer,target=/w,type=bind",
        "workspaceFolder": "/w""#;
    refused(part, common::inner(), "project folder the server opens");
    s.engine.misbehave("the engine has no swap limit");
    refused("", common::inner(), "SwapLimit");
    s.engine.misbehave("the machine is small");
    refused("", common::inner(), "has only 2048 MiB");
}

/// AK-27, behaviour 72: the folder of kept builds holds only the one in use; what is not a build
/// stays, and no link is followed.
#[test]
fn builds_no_longer_in_use_are_removed() {
    let s = setup("clean");
    let runtime = s.dir.join("runtime");
    let program = s.dir.join("program");
    let keep = |text: &str| {
        std::fs::write(&program, text).unwrap();
        Backend::keep(&runtime, &program, common::VERSION).unwrap()
    };
    let (old, new) = (keep("one build"), keep("another build"));
    std::fs::create_dir(runtime.join(".new-0-0")).unwrap();
    let making = runtime.join(format!(".new-{}-99", std::process::id()));
    std::fs::create_dir(&making).unwrap();
    std::fs::create_dir(runtime.join("notes")).unwrap();
    let elsewhere = s.dir.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("kept"), "").unwrap();
    let link = runtime.join("c".repeat(64));
    std::os::unix::fs::symlink(&elsewhere, &link).unwrap();

    assert_eq!(new.remove_others().unwrap(), 2);
    assert!(!old.path().exists() && !runtime.join(".new-0-0").exists());
    assert!(new.path().exists() && making.exists() && runtime.join("notes").exists());
    assert!(link.is_symlink() && elsewhere.join("kept").exists());
    assert_eq!(new.remove_others().unwrap(), 0);
    let inner = Inner {
        backend: new.clone(),
        ..common::inner()
    };
    start(&s, "", inner).unwrap();
    use std::os::unix::fs::PermissionsExt;
    let folder = new.path().parent().unwrap();
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// AK-20, behaviour 55: the server's build is kept by its hash, and a changed one starts nothing.
#[test]
fn a_changed_backend_file_starts_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let s = setup("changed");
    let program = s.dir.join("program");
    std::fs::write(&program, "one build").unwrap();
    let keep = || Backend::keep(&s.dir.join("runtime"), &program, common::VERSION).unwrap();
    let backend = keep();
    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o7777;
    let folder = backend.path().parent().unwrap().to_owned();
    assert_eq!((mode(backend.path()), mode(&folder)), (0o555, 0o555));
    assert_eq!(keep().path(), backend.path(), "the same build is kept once");
    assert_eq!(std::fs::read_dir(s.dir.join("runtime")).unwrap().count(), 1);

    let inner = Inner {
        backend: backend.clone(),
        ..common::inner()
    };
    start(&s, "", inner.clone()).unwrap();
    let made = s.engine.created().len();
    let writable = |on: u32| {
        let mode = std::fs::Permissions::from_mode(on);
        std::fs::set_permissions(backend.path(), mode).unwrap();
    };
    writable(0o755);
    assert!(start(&s, "", inner.clone()).is_err(), "a writable file");
    std::fs::write(backend.path(), "two build").unwrap();
    writable(0o555);
    let e = start(&s, "", inner).unwrap_err().to_string();
    assert!(e.contains("was changed"), "{e}");
    assert_eq!(s.engine.created().len(), made, "nothing was made");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Behaviours 70 and 71: how a container ended is its own, with code, reason and time by the engine's
/// word; the gateway beside it did not end, and nothing of the end is said while it runs again.
#[test]
fn an_end_is_reported_for_its_container_with_code_reason_and_time() {
    let s = setup("end");
    let started = start(&s, "", common::inner()).unwrap();
    let host = DockerHost::Unix(s.engine.socket.clone());
    let end = |of: &str| ended(&host, of).unwrap();
    let running = s.engine.running_made();
    let gateway = running.iter().find(|n| **n != started.name).unwrap();
    assert!(end(&started.container).is_none() && end(gateway).is_none());

    s.engine.workspaces_end("2026-12-22T10:00:00Z", true);
    let Ended { why, at } = end(&started.container).unwrap();
    assert!(why.contains("out of memory"), "{why}");
    assert_eq!(at, "2026-12-22T10:00:00Z");
    assert!(end(gateway).is_none());

    s.engine.outside_set(&started.name, true);
    assert!(end(&started.container).is_none());
    s.engine.workspaces_end("2026-12-22T11:00:00Z", false);
    let Ended { why, at } = end(&started.container).unwrap();
    assert!(why.contains("exit code 0"), "{why}");
    assert_eq!(at, "2026-12-22T11:00:00Z");
}
