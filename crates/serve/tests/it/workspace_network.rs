//! `SPEC-0387` in the server, on the fake engine (M18.5): a running workspace whose network, gateway or
//! container is not as its start made it ends (AK-16, behaviour 37), and a project with a Dockerfile
//! starts only through the operator's builder (AK-20, behaviour 36b).

use std::time::{Duration, Instant};

use ferris_idea_containers::devcontainer::context::append_file;
use ferris_idea_containers::devcontainer::session::hash;
use ferris_idea_containers::{ContainerAction, DockerHost};
use ferris_idea_netguard::gateway::container_name;
use ferris_idea_operations::workspace::State;
use serde_json::{Value, json};

use crate::workspace_start::{PEER, RUNNER, Setup, WAIT, gateway, setup};

impl Setup {
    /// The name of the running workspace's gateway.
    fn gateway(&self) -> String {
        let list: Value = serde_json::from_str(&self.list()).unwrap();
        let mut found = Vec::new();
        strings(&list, &mut found);
        let running = self.engine.running_made();
        let names = found.iter().filter_map(|id| container_name(id).ok());
        let mut mine = names.filter(|n| running.contains(n));
        mine.next().expect("a gateway")
    }

    /// Looks until a record says `what`: one check at a time is under way.
    fn look_until(&self, what: &str) {
        let since = Instant::now();
        while !self.said(what) {
            assert!(since.elapsed() < WAIT, "no record says {what:?}");
            self.server.look();
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The next looks end the workspace, with `why` as what its people learn.
    fn ends_unsound(&self, why: &str) {
        self.look_until("server | container.check | shop | failed: ");
        let state = self.until("failed", |s| matches!(s, State::Failed(_)));
        assert!(format!("{state:?}").contains(why), "{state:?}");
        self.until("gone", |_| !self.list().contains("shop"));
        self.nothing_left();
    }

    /// How often the programs of a workspace were asked to end.
    fn asked_to_end(&self) -> usize {
        let bodies = self.engine.bodies();
        bodies.iter().filter(|b| b.contains("kill -TERM")).count()
    }
}

fn strings(v: &Value, found: &mut Vec<String>) {
    match v {
        Value::String(s) => found.push(s.clone()),
        Value::Array(all) => all.iter().for_each(|v| strings(v, found)),
        Value::Object(all) => all.values().for_each(|v| strings(v, found)),
        _ => {}
    }
}

/// A sound workspace goes on; a gateway that ended is started again, the same one, and recorded.
#[test]
fn a_gateway_that_ended_comes_back_and_the_workspace_goes_on() {
    let s = setup(&gateway(), None);
    s.run();
    let (name, made) = (s.gateway(), s.engine.created().len());
    let host = DockerHost::Unix(s.engine.socket.clone());
    host.act(&name, ContainerAction::Stop).unwrap();
    assert!(!s.engine.running_made().contains(&name));
    s.look_until("server | container.gateway | shop | it had ended and was started again");
    assert!(s.engine.running_made().contains(&name));
    assert_eq!(s.engine.created().len(), made, "none is made in its place");
    assert_eq!(s.project.state(), State::Running);
    assert!(!s.said("container.check"));
}

/// A workspace that joined another network ends with the reason and without the time its programs
/// otherwise get; the next start is a new one.
#[test]
fn a_workspace_with_another_way_out_ends_at_once() {
    let s = setup(&gateway(), None);
    s.run();
    s.engine.misbehave("the workspace is on a second network");
    s.ends_unsound("network");
    assert_eq!(s.asked_to_end(), 0);
    s.engine.misbehave("");
    s.run();
    assert!(s.project.stop_for("owner", &RUNNER).unwrap());
    s.until("stopped", |s| *s == State::Stopped);
    assert_eq!(s.asked_to_end(), 1, "an ordinary stop still asks");
}

/// A gateway that comes back with another address is of no use to the workspace; nor is one that is gone.
#[test]
fn a_workspace_without_its_gateway_ends() {
    let s = setup(&gateway(), None);
    s.run();
    let host = DockerHost::Unix(s.engine.socket.clone());
    host.act(&s.gateway(), ContainerAction::Stop).unwrap();
    s.engine.misbehave("the gateway has another address");
    s.ends_unsound("another address");
    s.engine.misbehave("");
    s.run();
    host.act(&s.gateway(), ContainerAction::Remove).unwrap();
    s.ends_unsound("");
}

/// The archive a builder leaves for an image of one layer.
fn built(dir: &std::path::Path) -> Vec<u8> {
    let sha = |data: &[u8]| {
        let file = dir.join("hashed");
        std::fs::write(&file, data).unwrap();
        hash(&file)
            .unwrap()
            .trim_start_matches("sha256:")
            .to_owned()
    };
    let layer = b"one";
    let ids = [format!("sha256:{}", sha(b"unpacked one"))];
    let config = json!({"architecture": "arm64", "rootfs": {"type": "layers", "diff_ids": ids}});
    let config = config.to_string().into_bytes();
    let (name, packed) = (
        format!("sha256:{}", sha(&config)),
        format!("{}.tar.gz", sha(layer)),
    );
    let list = json!([{"Config": name, "RepoTags": ["other:1"], "Layers": [packed]}]).to_string();
    let mut tar = Vec::new();
    for (name, data) in [
        (name.as_str(), &config[..]),
        (&packed, &layer[..]),
        ("manifest.json", list.as_bytes()),
    ] {
        append_file(&mut tar, name, 0o644, data).unwrap();
    }
    tar.resize(tar.len() + 1024, 0);
    tar
}

/// A project with a Dockerfile runs what the operator's builder made; without a builder nothing is made
/// for it, and the reason names the setting.
#[test]
fn a_dockerfile_is_built_by_the_operators_builder_only() {
    let write = |s: &Setup| {
        let root = s.dir.path().canonicalize().unwrap();
        let folder = root.join("data/projects/shop");
        let inside = folder.display().to_string();
        let file = json!({"build": {"dockerfile": "Dockerfile"}, "workspaceFolder": inside,
            "workspaceMount": format!("type=bind,source=${{localWorkspaceFolder}},target={inside}")});
        let place = folder.join(".devcontainer");
        std::fs::write(place.join("devcontainer.json"), file.to_string()).unwrap();
        std::fs::write(place.join("Dockerfile"), "FROM alpine\n").unwrap();
        s.engine.build_leaves(b'0', built(&root));
    };
    let s = setup(&gateway(), None);
    write(&s);
    assert_eq!(s.ask(&RUNNER), "workspace-starting");
    let failed = s.until("failed", |s| matches!(s, State::Failed(_)));
    let failed = format!("{failed:?}");
    assert!(failed.contains("workspaces.builder_image"), "{failed}");
    assert!(s.engine.created().is_empty() && s.engine.contexts().is_empty());

    let builder = format!("ghcr.io/acme/kaniko@sha256:{}", "c".repeat(64));
    let s = setup(
        &format!("{}\nbuilder_image = \"{builder}\"", gateway()),
        None,
    );
    write(&s);
    s.run();
    let context = s.engine.contexts();
    assert_eq!(context.len(), 1, "the builder got the project's files once");
    assert_eq!(s.engine.running_made().len(), 2, "container and gateway");
    let image = s.project.status(&RUNNER)["image"].clone();
    assert_eq!(image, "built from the project's Dockerfile");
    assert!(s.said(&format!("built from the project's Dockerfile by {builder}")));

    // SPEC-0386 behaviour 53: the next start names a changed Dockerfile, although the file that names it
    // is the same.
    assert!(s.project.stop_for(PEER, &RUNNER).unwrap());
    s.until("stopped", |s| *s == State::Stopped);
    let folder = s.dir.path().join("data/projects/shop/.devcontainer");
    std::fs::write(folder.join("Dockerfile"), "FROM alpine\nRUN true\n").unwrap();
    assert_eq!(s.ask(&RUNNER), "workspace-starting");
    let changes = s.project.status(&RUNNER)["changes"].clone();
    assert_eq!(changes, json!([{"what": "image", "change": "changed"}]));
}
