//! SPEC-0323 v17 AK-56: a paired device joins a project room by a link that names the host by its
//! pairing key, over a real listener with the Noise handshake. The device is the person, its
//! rights cap the link's role, and a link never pairs.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ferris_idea_pairing::{
    Console, Limits, ListenOptions, Side, Store, Timing, fingerprint, listen, start_pairing,
};
use ferris_idea_remote::room_paired::key_hash;
use ferris_idea_remote::{PairedRoomLink, join_paired};
use ferris_idea_session::room::{self, RoomConfig};
use ferris_idea_session::{Backend, BackendConfig, ClientSession, Right, in_process};
use serde_json::{Value, json};

/// The host's console: confirms and grants what the test sets.
struct Host {
    lines: Mutex<Vec<String>>,
    grant: Mutex<Vec<Right>>,
}

impl Console for Host {
    fn show(&self, line: &str) {
        self.lines.lock().unwrap().push(line.to_owned());
    }
    fn confirm(&self, _: &str, _: &str, _: &str) -> bool {
        true
    }
    fn rights(&self, _: &str, _: &[Right]) -> Vec<Right> {
        self.grant.lock().unwrap().clone()
    }
}

impl Host {
    fn code(&self) -> String {
        let lines = self.lines.lock().unwrap();
        let line = lines.iter().find(|l| l.contains(" code ")).unwrap();
        let code = line.rsplit(" code ").next().unwrap();
        code.split_whitespace().next().unwrap().to_owned()
    }
}

fn private(root: &Path, name: &str) -> PathBuf {
    let p = root.join(name);
    std::fs::create_dir_all(&p).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).unwrap();
    p
}

fn window(root: &Path, name: &str) -> Store {
    Store::open_file(Side::Window, &private(root, name).join("remote")).unwrap()
}

fn status(s: &ClientSession) -> Value {
    s.call_within("room.status", json!({}), Duration::from_secs(10))
        .unwrap()
}

#[test]
fn a_paired_device_joins_a_room_by_link() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().canonicalize().unwrap();
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
    let project = private(&root, "project");
    std::fs::write(project.join("a.txt"), "hello\n").unwrap();
    let folder = project.display().to_string();

    // The host: a backend with a room, its owner on a session of their own, a runner link.
    let state = private(&root, "state");
    let backend = Backend::new(BackendConfig {
        state_dir: Some(state.clone()),
        folder: Some(project.clone()),
        peer: "ssh:owner@host".into(),
        ..BackendConfig::default()
    });
    room::bind(
        &backend,
        RoomConfig {
            tick: Duration::from_millis(20),
            ..RoomConfig::default()
        },
    );
    let (side, server) = in_process();
    let b = backend.clone();
    std::thread::spawn(move || b.serve(server));
    let owner = ClientSession::open(side, &folder, "t", "h", None).unwrap();
    owner
        .call_within(
            "room.create",
            json!({"name": "demo"}),
            Duration::from_secs(10),
        )
        .unwrap();
    let short = owner
        .call_within(
            "room.share",
            json!({"role": "editor"}),
            Duration::from_secs(10),
        )
        .unwrap()["link"]
        .as_str()
        .unwrap()
        .to_owned();

    // Its paired listener on loopback, as `ferris-idea serve --pair` runs it.
    let host_store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    let host_key = host_store.identity().unwrap().public;
    let console = Arc::new(Host {
        lines: Mutex::default(),
        grant: Mutex::new(vec![Right::View, Right::Edit, Right::VcsWrite]),
    });
    let running = listen(
        ListenOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            new_device: false,
            qr: false,
            timing: Timing::default(),
            limits: Limits::default(),
        },
        host_store,
        backend.clone(),
        console.clone(),
    )
    .unwrap();
    let address = running.addr.to_string();

    // The sharer's window pinned the host's key; it composes the link from it.
    let link = PairedRoomLink::compose(&short, &host_key, &folder, "editor", None).unwrap();
    assert_eq!(link.key, key_hash(&host_key));

    // A device paired with the code and six digits, granted view, edit and vcs-write.
    let laptop = window(&root, "laptop");
    let laptop_id = laptop.identity().unwrap();
    let pending = start_pairing(&address, &console.code(), &laptop_id, "laptop").unwrap();
    pending.confirm(&laptop).unwrap();
    let (mut p, answer) = join_paired(&link, laptop, laptop_id.clone(), None).unwrap();
    assert_eq!(answer["role"], "editor", "{answer}");
    let device_id = format!("device:{}", fingerprint(&laptop_id.public));
    // The owner sees the device as the person, in the room with the capped role.
    let seen = status(&owner);
    let me = seen["participants"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == device_id.as_str())
        .cloned()
        .unwrap_or_else(|| panic!("{seen}"));
    assert_eq!(
        (
            me["kind"].as_str(),
            me["name"].as_str(),
            me["role"].as_str()
        ),
        (Some("device"), Some("laptop"), Some("editor")),
        "{seen}"
    );
    assert!(seen["members"].get(&device_id).is_some(), "{seen}");
    let edit = p.session.open_doc("a.txt").unwrap().text();
    assert_eq!(edit, "hello\n");
    let _ = p.close(ferris_idea_remote::Unsaved::Discard);

    // A device the host granted every right joins as the link says and no further (v24); one that
    // may only look stays a viewer with the same link.
    for (name, rights, role) in [
        ("desk", Right::ALL.to_vec(), "editor"),
        ("tablet", vec![Right::View], "viewer"),
    ] {
        let store = window(&root, name);
        let id = store.identity().unwrap();
        let rights: Vec<_> = rights.iter().map(|r| r.name().to_owned()).collect();
        Store::open_file(Side::Serve, &state.join("remote"))
            .unwrap()
            .add_device(&id.public, name, &rights)
            .unwrap();
        store.add_host(&address, &host_key).unwrap();
        let (_q, answer) = join_paired(&link, store, id, None).unwrap();
        assert_eq!(answer["role"], role, "{name}: {answer}");
    }

    // A window not paired with the host is refused before anything connects and keeps no pin.
    let stranger = window(&root, "stranger");
    let stranger_id = stranger.identity().unwrap();
    let e = join_paired(&link, stranger, stranger_id.clone(), None)
        .err()
        .unwrap()
        .to_string();
    assert!(e.contains("not paired with the room's host"), "{e}");
    assert!(window(&root, "stranger").hosts().unwrap().is_empty());
    assert!(
        !status(&owner)["members"]
            .to_string()
            .contains(&fingerprint(&stranger_id.public))
    );

    // A link naming another key finds no paired path either, though the laptop is paired.
    let other = PairedRoomLink::compose(&short, &[9u8; 32], &folder, "editor", None).unwrap();
    let e = join_paired(&other, window(&root, "laptop"), laptop_id, None)
        .err()
        .unwrap()
        .to_string();
    assert!(e.contains("not paired with the room's host"), "{e}");
    running.stop();
}
