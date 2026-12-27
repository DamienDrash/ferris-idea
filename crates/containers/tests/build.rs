//! SPEC-0387 AK-20 (behaviour 36b): a web IDE workspace whose image is built inside the workspace's own
//! lock, against the fake Engine API, and every way in which nothing of a build starts.
#![cfg(unix)]

mod common;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use ferris_idea_containers::DockerHost;
use ferris_idea_containers::devcontainer::builder::RESULT_LIMIT;
use ferris_idea_containers::devcontainer::context::append_file;
use ferris_idea_containers::devcontainer::private::{Network, Private, SERVER_LABEL};
use ferris_idea_containers::devcontainer::up::{Isolation, Started, UpError, down, up};
use ferris_idea_containers::devcontainer::{CAPABILITIES, Plan, plan};
use ferris_idea_containers::fake::FakeEngine;
use ferris_idea_netguard::SecretFiles;
use ferris_idea_netguard::gateway::Egress;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const WS: &str = "k3x9q2m7ab";
const NET: &str = "ferris-ws-k3x9q2m7ab";
const BUILT: &str = "localhost/ferris-idea-build:k3x9q2m7ab";
const VALUE: &str = "not-a-real-secret-0815";
const FILE: &str = r#"{"build": {"dockerfile": "Dockerfile", "target": "dev",
    "args": {"MODE": "x=1", "https_proxy": "http://evil:1"}}, "postCreateCommand": "echo made"}"#;

fn by_digest(name: &str) -> String {
    format!("{name}@sha256:{}", "a".repeat(64))
}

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
    // Unix socket paths are short: keep them under /tmp.
    let dir = PathBuf::from(format!("/tmp/idb-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("shop/.devcontainer")).unwrap();
    common::own(&dir.join("shop"));
    std::fs::write(
        dir.join("shop/.devcontainer/Dockerfile"),
        "FROM alpine AS dev\n",
    )
    .unwrap();
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    engine.workspaces();
    engine.build_leaves(b'0', tar(&image(&[b"one", b"two"])));
    let host = DockerHost::Unix(engine.socket.clone());
    Setup { engine, host, dir }
}

impl Setup {
    fn plan(&self, text: &str) -> Plan {
        let file = self.dir.join("shop/.devcontainer/devcontainer.json");
        std::fs::write(&file, text).unwrap();
        plan(&self.dir.join("shop"), &file).unwrap()
    }

    fn up(&self, text: &str, private: Private) -> Result<Started, UpError> {
        let private = Network::Private(private);
        up(&self.host, &self.plan(text), Isolation::Container, &private)
    }

    /// Starts `FILE`, which must fail, and answers the reason: nothing runs, nothing is left.
    fn fails(&self, private: Private) -> UpError {
        let e = self.up(FILE, private).unwrap_err();
        assert_eq!(self.engine.running_made(), Vec::<String>::new(), "{e}");
        assert!(!self.engine.networks_made().contains(&NET.to_owned()));
        assert_eq!(self.engine.loaded().0, Vec::<String>::new(), "{e}");
        let bodies = self.engine.bodies();
        assert!(!bodies.iter().any(|b| b.contains("echo made")), "{e}");
        assert!(!e.to_string().contains(VALUE), "{e}");
        e
    }

    fn attached(&self) -> bool {
        self.engine.seen().iter().any(|r| r.contains("/attach"))
    }
}

fn without_builder() -> Private {
    let mut secrets = SecretFiles::default();
    secrets.add("npmrc", VALUE.into()).unwrap();
    let hub = Egress {
        host: "registry-1.docker.io".into(),
        port: 443,
    };
    let gateway = by_digest("ghcr.io/acme/ide");
    Private::new(WS, vec![hub], Some(&gateway), secrets, common::inner())
        .unwrap()
        .ready_within(Duration::from_millis(300))
}

fn private() -> Private {
    without_builder()
        .with_builder(&by_digest("ghcr.io/acme/kaniko"))
        .unwrap()
}

fn sha(data: &[u8]) -> String {
    let hash = Sha256::digest(data);
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

type Entries = Vec<(String, Vec<u8>)>;

/// The archive the builder writes for `layers`: configuration, layers, list.
fn image(layers: &[&[u8]]) -> Entries {
    let ids: Vec<String> = layers
        .iter()
        .map(|l| format!("sha256:{}", sha(&[b"unpacked ", *l].concat())))
        .collect();
    let config = json!({"architecture": "arm64", "rootfs": {"type": "layers", "diff_ids": ids}})
        .to_string()
        .into_bytes();
    let config_name = format!("sha256:{}", sha(&config));
    let mut out = vec![(config_name.clone(), config)];
    for l in layers {
        out.push((format!("{}.tar.gz", sha(l)), l.to_vec()));
    }
    let names: Vec<&String> = out[1..].iter().map(|(n, _)| n).collect();
    let list = json!([{"Config": config_name, "RepoTags": ["evil/other:1"], "Layers": names}]);
    out.push(("manifest.json".into(), list.to_string().into_bytes()));
    out
}

fn tar(entries: &Entries) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in entries {
        append_file(&mut out, name, 0o644, data).unwrap();
    }
    out.resize(out.len() + 1024, 0);
    out
}

fn list(entries: &mut Entries, change: impl Fn(&mut Value)) {
    let at = entries.len() - 1;
    let mut v: Value = serde_json::from_slice(&entries[at].1).unwrap();
    change(&mut v);
    entries[at].1 = v.to_string().into_bytes();
}

#[test]
fn a_build_runs_in_the_workspaces_lock_and_its_image_starts_by_id() {
    let s = setup("ok");
    let started = s.up(FILE, private()).unwrap();
    assert!(started.network_isolated);
    assert_eq!(started.build_runtime.as_deref(), Some("runc"));
    let made = s.engine.created();
    let (builder, ws) = (&made[1], &made[2]);
    assert_eq!(made.len(), 3);
    // A server that starts again finds what it left of a build by its own id.
    assert_eq!(builder["Labels"][SERVER_LABEL], common::SERVER);

    // The same lock as the workspace's, but no secret, no folder of the server and no cache.
    for field in [
        "NetworkMode",
        "CapDrop",
        "CapAdd",
        "SecurityOpt",
        "PidsLimit",
        "Memory",
        "MemorySwap",
        "NanoCpus",
        "Runtime",
        "PidMode",
        "IpcMode",
        "UsernsMode",
        "PortBindings",
    ] {
        let of = |b: &Value| b["HostConfig"][field].clone();
        assert!(!of(ws).is_null(), "{field}");
        assert_eq!(of(builder), of(ws), "{field}");
    }
    let limits = &builder["HostConfig"];
    assert_eq!(limits["CapAdd"], json!(CAPABILITIES));
    assert_eq!(
        limits["Mounts"],
        json!([{"Type": "volume", "Target": "/kaniko/out"}])
    );
    assert!(limits["Tmpfs"].is_null() && limits["Binds"].is_null());
    assert_eq!(limits["LogConfig"]["Config"]["max-size"], "1m");
    assert_eq!(builder["Image"], by_digest("ghcr.io/acme/kaniko"));
    assert_eq!(builder["Entrypoint"], json!(["/kaniko/executor"]));
    let command: Vec<String> = serde_json::from_value(builder["Cmd"].clone()).unwrap();
    for part in [
        "--context=tar://stdin",
        "--no-push",
        "--cache=false",
        "--dockerfile=Dockerfile",
        "--target=dev",
        "--build-arg=MODE=x=1",
        "--build-arg=HTTPS_PROXY=http://172.20.0.2:3128",
    ] {
        assert!(command.iter().any(|c| c == part), "{part}: {command:?}");
    }
    let builders = builder.to_string();
    assert!(
        !builders.contains("evil") && !builders.contains(VALUE),
        "{builders}"
    );

    // Asked and checked while it waits, then the context, and it is gone before the workspace is made.
    let seen = s.engine.seen();
    let at = |what: &str| seen.iter().position(|r| r.contains(what)).unwrap();
    let last = |what: &str| seen.iter().rposition(|r| r.contains(what)).unwrap();
    assert!(at("/stats?") < at("/attach?"), "{seen:#?}");
    assert!(at("/attach?") < at("/archive?") && at("/archive?") < at("/images/load"));
    let gone = seen
        .iter()
        .rposition(|r| r.starts_with("DELETE") && r.contains("v=1"))
        .unwrap();
    assert!(at("/images/load") < gone && gone < last("/containers/create"));

    // The context is a gzip archive of the folder.
    let context = &s.engine.contexts()[0];
    let mut child = std::process::Command::new("tar")
        .args(["-tzf", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(context).unwrap();
    let names = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    assert_eq!(names, "Dockerfile\ndevcontainer.json\n");

    // The server chose the name, whatever the result says, and the start names the image by its id.
    assert_eq!(s.engine.loaded(), (vec![BUILT.to_owned()], 0));
    let id = ws["Image"].as_str().unwrap();
    assert!(id.starts_with("sha256:") && id.len() == 71, "{id}");

    // Another start builds anew in a new builder; the image goes with its workspace.
    s.up(FILE, private()).unwrap();
    assert_eq!(s.engine.contexts().len(), 2);
    assert!(down(&s.host, &s.plan(FILE)).unwrap());
    assert_eq!(s.engine.loaded().0, Vec::<String>::new());
    assert_eq!(s.engine.running_made(), Vec::<String>::new());
}

/// Nothing of the project, not even its context, reaches a builder that is not locked in as planned.
#[test]
fn a_builder_that_is_not_locked_in_never_gets_the_context() {
    for (n, (fault, says)) in [
        ("the workspace is on a second network", "another network"),
        ("the workspace publishes a port", "publishes a port"),
        ("the workspace has raw sockets", "added capability NET_RAW"),
        (
            "a right appears with the start",
            "added capability NET_ADMIN",
        ),
        ("the workspace is privileged", "is privileged"),
        ("the workspace has a device", "has a device"),
        (
            "the workspace shares the host network stack",
            "share a namespace",
        ),
        ("the workspace runs in another runtime", "another Runtime"),
        ("the size was left out", "another MemorySwap"),
        ("the engine's socket is mounted", "nobody planned"),
        ("a stranger is in the network", "foreign member"),
        ("no limit holds", "does not enforce the limit of its memory"),
        ("the processes are not limited", "number of processes"),
        ("the processor is not limited", "processor time"),
        ("the workspace does not start", "OCI runtime"),
        (
            "the builder is another program",
            "does not start /kaniko/executor",
        ),
        (
            "the builder ends at once",
            "before it got the build context",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let s = setup(&format!("l{n}"));
        s.engine.misbehave(fault);
        let e = s.fails(private()).to_string();
        assert!(e.contains(says), "{fault}: {e}");
        assert!(!s.attached(), "{fault}: the context was sent");
        // The next start of a healthy engine works: nothing is in its way.
        s.engine.misbehave("");
        s.up(FILE, private()).unwrap();
    }
}

#[test]
fn a_failed_build_says_why_and_shows_its_log_as_text() {
    for (n, (fault, says)) in [
        ("the build fails", "exit code 1"),
        ("the build runs out of memory", "workspaces.memory_mib"),
        ("the build is killed", "workspaces.memory_mib"),
        ("the builder never ends", "longer than a start"),
    ]
    .into_iter()
    .enumerate()
    {
        let s = setup(&format!("e{n}"));
        // More than the connection holds: a builder that never reads does not hold the start up.
        std::fs::write(s.dir.join("shop/.devcontainer/big"), vec![7; 3 << 20]).unwrap();
        s.engine.misbehave(fault);
        let e = s.fails(private().start_within(Duration::from_secs(2)));
        let UpError::Build { message, output } = e else {
            panic!("{fault}: {e}")
        };
        assert!(message.contains(says), "{fault}: {message}");
        assert_eq!(output, "INFO[0001] RUN make\nmake: ]0;titleno rule\n");
    }
}

/// A step can change what the builder writes: every such result is refused with its reason, and the
/// engine has no image of it.
#[test]
fn a_result_a_step_changed_is_refused() {
    let good = || image(&[b"one", b"two"]);
    let changed = |change: &dyn Fn(&mut Entries)| {
        let mut e = good();
        change(&mut e);
        tar(&e)
    };
    let mut link = tar(&good());
    link[512 + 512 + 156] = b'2';
    let mut whole = tar(&good());
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "does not match its digest",
            changed(&|e| e[1].1 = b"ONE".into()),
        ),
        (
            "configuration was changed",
            changed(&|e| e[0].1.extend(b" ")),
        ),
        ("is not a file", link),
        (
            "writes no \"../../etc/cron.d/x\"",
            changed(&|e| e.insert(1, ("../../etc/cron.d/x".into(), b"x".to_vec()))),
        ),
        (
            "writes no \"repositories\"",
            changed(&|e| e.insert(1, ("repositories".into(), b"{}".to_vec()))),
        ),
        ("twice", changed(&|e| e.insert(2, e[1].clone()))),
        (
            "more than one configuration",
            changed(&|e| e.insert(1, e[0].clone())),
        ),
        ("no configuration", changed(&|e| drop(e.remove(0)))),
        ("no list", changed(&|e| drop(e.pop()))),
        (
            "follows its list",
            changed(&|e| e.push(("manifest.json".into(), b"[]".to_vec()))),
        ),
        (
            "does not name one image",
            changed(&|e| list(e, |v| *v = json!([v[0], v[0]]))),
        ),
        (
            "does not name one image",
            changed(&|e| list(e, |v| v[0]["Config"] = json!("other.json"))),
        ),
        (
            "which is not there",
            changed(&|e| list(e, |v| v[0]["Layers"][1] = json!("../x.tar.gz"))),
        ),
        (
            "does not name",
            changed(&|e| list(e, |v| v[0]["Layers"] = json!([v[0]["Layers"][0]]))),
        ),
        (
            "another number of layers",
            changed(&|e| {
                list(e, |v| {
                    let first = v[0]["Layers"][0].clone();
                    v[0]["Layers"].as_array_mut().unwrap().push(first);
                });
            }),
        ),
        (
            "names no layers",
            changed(&|e| {
                e[0].1 = br#"{"rootfs":{"diff_ids":["sha256:xyz"]}}"#.to_vec();
                e[0].0 = format!("sha256:{}", sha(&e[0].1));
            }),
        ),
        ("ends early", {
            whole.truncate(1200);
            whole
        }),
        ("ends early", Vec::new()),
    ];
    for (n, (says, bytes)) in cases.into_iter().enumerate() {
        let s = setup(&format!("r{n}"));
        s.engine.build_leaves(b'0', bytes);
        let e = s.fails(private()).to_string();
        assert!(
            e.contains("result was refused") && e.contains(says),
            "{says}: {e}"
        );
        assert_eq!(s.engine.loaded(), (vec![], 1), "{says}: the load broke off");
    }
    // In the place of the file: a link, a folder, nothing.
    for (n, kind) in b"215".iter().copied().enumerate() {
        let s = setup(&format!("k{n}"));
        s.engine.build_leaves(kind, Vec::new());
        let e = s.fails(private()).to_string();
        assert!(e.contains("a link or a folder"), "{e}");
        assert_eq!(s.engine.loaded(), (vec![], 0));
    }
}

#[test]
fn an_engine_that_shows_another_image_starts_nothing() {
    for (n, (fault, says)) in [
        ("the disk is full", "no space left"),
        ("the engine shows other layers", "shows other layers"),
        (
            "another image was started",
            "another image than the one built",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let s = setup(&format!("i{n}"));
        s.engine.misbehave(fault);
        let e = s.fails(private()).to_string();
        assert!(e.contains(says), "{fault}: {e}");
    }
}

/// The limit is what is taken, to the byte; an image far beyond one buffer passes whole.
#[test]
fn a_large_image_passes_and_one_over_the_limit_does_not() {
    const { assert!(RESULT_LIMIT >= 1 << 30) };
    let s = setup("large");
    let layer: Vec<u8> = (0..24u32 << 20).map(|n| ((n * 31) >> 7) as u8).collect();
    let bytes = tar(&image(&[&layer, b"two"]));
    let size = bytes.len() as u64;
    s.engine.build_leaves(b'0', bytes.clone());
    s.up(FILE, private().with_result_limit(size)).unwrap();
    assert_eq!(s.engine.loaded(), (vec![BUILT.to_owned()], 0));
    let s = setup("larger");
    s.engine.build_leaves(b'0', bytes);
    let e = s.fails(private().with_result_limit(size - 1)).to_string();
    assert!(e.contains("has 25 MiB, and at most 24 MiB"), "{e}");
    assert_eq!(s.engine.loaded(), (vec![], 0), "nothing of it was sent");
}

#[test]
fn what_a_build_may_not_have_is_refused_before_anything_is_touched() {
    let s = setup("plan");
    // The operator names the builder, by digest only.
    for bad in ["ghcr.io/acme/kaniko:1", "", "ghcr.io/acme/kaniko@sha256:ab"] {
        let e = without_builder().with_builder(bad).unwrap_err().to_string();
        assert!(e.contains("workspaces.builder_image"), "{bad}: {e}");
    }
    let e = s.up(FILE, without_builder()).unwrap_err();
    assert!(matches!(e, UpError::NoBuildUnderIsolation(_)), "{e}");
    let e = e.to_string();
    assert!(
        e.contains("workspaces.builder_image") && e.contains("@sha256:"),
        "{e}"
    );

    let args = |a: &str| format!(r#"{{"build": {{"dockerfile": "Dockerfile", "args": {a}}}}}"#);
    for (text, says) in [
        (args(r#"{"NPM_TOKEN": "abc"}"#), "build.args: "),
        (args(r#"{"A": "ghp_abc"}"#), "build.args: "),
        (
            format!(
                r#"{{"image": "{}"}}"#,
                by_digest("localhost/ferris-idea-build")
            ),
            "built for a workspace",
        ),
        (
            format!(
                r#"{{"image": "{}"}}"#,
                by_digest("LOCALHOST/ferris-idea-build")
            ),
            "built for a workspace",
        ),
    ] {
        let e = s.up(&text, private()).unwrap_err().to_string();
        assert!(e.contains(says) && !e.contains("abc"), "{text}: {e}");
    }

    // Features stay refused, on an image and on a build.
    let node = by_digest("ghcr.io/devcontainers/features/node:1");
    let on: BTreeMap<&str, String> = BTreeMap::from([
        ("image", format!(r#""image": "{}""#, by_digest("alpine"))),
        ("build", r#""build": {"dockerfile": "Dockerfile"}"#.into()),
    ]);
    for (what, source) in on {
        let p = s
            .plan(&format!(r#"{{{source}, "features": {{"{node}": {{}}}}}}"#))
            .with_registries(&["ghcr.io/devcontainers/features".to_owned()]);
        assert!(p.can_start(), "{what}: {:?}", p.refused);
        let private = Network::Private(private());
        let e = up(&s.host, &p, Isolation::Container, &private).unwrap_err();
        assert!(
            matches!(e, UpError::NoBuildUnderIsolation(_)),
            "{what}: {e}"
        );
        assert!(e.to_string().contains("features"), "{what}: {e}");
    }
    assert!(s.engine.seen().is_empty(), "{:?}", s.engine.seen());
}

/// Under gVisor the builder runs in gVisor too, also where the engine's default is another runtime.
#[test]
fn the_builder_runs_in_the_isolation_asked_for() {
    let s = setup("runsc");
    s.engine.offer_runtime("runsc");
    let private = Network::Private(private());
    let started = up(&s.host, &s.plan(FILE), Isolation::Gvisor, &private).unwrap();
    assert_eq!(started.build_runtime.as_deref(), Some("runsc"));
    let made = s.engine.created();
    assert_eq!(made[1]["HostConfig"]["Runtime"], "runsc");
    assert_eq!(made[2]["HostConfig"]["Runtime"], "runsc");
}
