//! The mobile core against a real listener over loopback (`SPEC-0326` AK-1 to AK-9): real TCP, real
//! hybrid Noise, a real session backend. Only the keychain is replaced by a map.
#![cfg(unix)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

use common::{Host, TestConsole, core, pair, start_host};
use ferris_idea_mobile::{EntryKind, MAX_FILE_BYTES, MobileCore, MobileError, RemoteProject};
use ferris_idea_pairing::{Limits, ListenOptions, Side, Store, Timing, listen};
use ferris_idea_session::{Backend, BackendConfig, Right};

#[test]
fn ak1_pair_list_open_and_read_with_view_only() {
    let host = start_host(true, false);
    let (_vault, core) = core();
    let fp = pair(&core, &host);
    assert_eq!(core.hosts().unwrap()[0].fingerprint, fp);

    let project = Arc::clone(&core)
        .open_project(host.address(), host.folder())
        .unwrap();
    assert_eq!(project.root(), host.folder());
    assert_eq!(project.rights(), ["view"]);
    let entries = project.list(".".to_owned()).unwrap();
    assert_eq!(entries[0].name, "src");
    assert_eq!(entries[0].kind, EntryKind::Directory);
    let readme = entries.iter().find(|e| e.name == "README.md").unwrap();
    assert_eq!(readme.kind, EntryKind::File);

    let file = project.read_file(readme.path.clone()).unwrap();
    assert_eq!(file.text.as_deref(), Some("# hello from the host\n"));

    let nested = project.list("src".to_owned()).unwrap();
    assert_eq!(nested[0].path, "src/main.rs");
    project.disconnect();
}

#[test]
fn ak2_keys_and_pins_are_only_in_the_vault() {
    let host = start_host(true, false);
    let (vault, core) = core();
    pair(&core, &host);
    assert_eq!(vault.get("identity").unwrap().len(), 64);
    let pins = String::from_utf8(vault.get("pins").unwrap()).unwrap();
    assert!(pins.contains(&host.address()), "{pins}");
    // Nothing that crosses to the interface carries a key.
    let shown = format!("{:?}", core.hosts().unwrap());
    let identity: String = vault.get("identity").unwrap()[32..]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert!(!shown.contains(&identity));
    assert!(!pins.contains(&identity));
}

#[test]
fn ak3_a_key_is_reused_and_a_damaged_one_is_not_replaced() {
    let (vault, core) = core();
    let host = start_host(true, false);
    pair(&core, &host);
    let key = vault.get("identity").unwrap();
    let second = start_host(true, false);
    pair(&core, &second);
    assert_eq!(vault.get("identity").unwrap(), key);

    let third = start_host(true, false);
    vault
        .values
        .lock()
        .unwrap()
        .insert("identity".into(), vec![1, 2, 3]);
    let e = core
        .clone()
        .begin_pairing(third.address(), third.code())
        .err()
        .unwrap();
    assert!(matches!(e, MobileError::Vault(_)), "{e}");
    assert_eq!(vault.get("identity").unwrap(), [1, 2, 3]);
}

#[test]
fn ak4_declining_stores_nothing() {
    let host = start_host(true, false);
    let (vault, core) = core();
    let p = core
        .clone()
        .begin_pairing(host.address(), host.code())
        .unwrap();
    p.decline();
    assert!(core.hosts().unwrap().is_empty());
    assert!(vault.get("pins").is_none());
    assert!(matches!(p.confirm(), Err(MobileError::Finished)));

    let refusing = start_host(false, false);
    let p = core
        .clone()
        .begin_pairing(refusing.address(), refusing.code())
        .unwrap();
    // The host may close before the phone's answer is written: then it reads as a broken pairing.
    assert!(matches!(
        p.confirm(),
        Err(MobileError::Declined | MobileError::Pairing(_))
    ));
    assert!(core.hosts().unwrap().is_empty());
}

#[test]
fn ak5_a_changed_host_key_is_refused() {
    let host = start_host(true, false);
    let (_vault, core) = core();
    pair(&core, &host);
    let address = host.address();
    let folder = host.folder();
    let Host {
        dir: _dir,
        project,
        running,
        console,
        backend: _,
    } = host;
    running.stop();
    drop(console);
    // A different machine (new key) now answers on the same address.
    let other = tempfile::tempdir().unwrap();
    std::fs::set_permissions(other.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let state = other.path().canonicalize().unwrap().join("state");
    std::fs::create_dir(&state).unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    let store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    let backend = Backend::new(BackendConfig {
        state_dir: Some(state.clone()),
        folder: Some(project),
        peer: "listener".into(),
        ..BackendConfig::default()
    });
    let console = Arc::new(TestConsole {
        confirm: true,
        grant: vec![Right::View],
        lines: Mutex::new(Vec::new()),
    });
    let mut attacker = None;
    for _ in 0..50 {
        match listen(
            ListenOptions {
                addr: address.parse().unwrap(),
                allow_network: false,
                qr: false,
                new_device: false,
                timing: Timing::default(),
                limits: Limits::default(),
            },
            Store::open_file(Side::Serve, &state.join("remote")).unwrap(),
            backend.clone(),
            console.clone(),
        ) {
            Ok(r) => {
                attacker = Some(r);
                break;
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
    drop(store);
    let _attacker = attacker.expect("the port became free");
    let e = Arc::clone(&core)
        .open_project(address, folder)
        .err()
        .unwrap();
    assert!(matches!(e, MobileError::ChangedKey(_)), "{e}");
}

#[test]
fn ak6_a_link_with_another_key_is_refused_before_any_digits() {
    let host = start_host(true, true);
    let (vault, core) = core();
    let link = host.link();
    let at = link.find("k=").unwrap() + 2;
    let mut wrong = link.clone();
    let flipped = if &link[at..at + 1] == "0" { "1" } else { "0" };
    wrong.replace_range(at..at + 1, flipped);
    let e = core.clone().begin_pairing_link(wrong).err().unwrap();
    assert!(matches!(e, MobileError::ChangedKey(_)), "{e}");
    assert!(vault.get("pins").is_none());

    // A failed attempt uses up that pairing window; the host shows a fresh link for the next one.
    let host = start_host(true, true);
    let p = core.clone().begin_pairing_link(host.link()).unwrap();
    p.confirm().unwrap();
    assert_eq!(core.hosts().unwrap().len(), 1);
    assert!(matches!(
        core.clone().begin_pairing_link("https://x".to_owned()),
        Err(MobileError::Address(_))
    ));
}

#[test]
fn ak7_paths_and_files_outside_the_rules_are_refused() {
    let host = start_host(true, false);
    let (_vault, core) = core();
    pair(&core, &host);
    let project = Arc::clone(&core)
        .open_project(host.address(), host.folder())
        .unwrap();
    assert!(project.list("../..".to_owned()).is_err());
    assert!(project.read_file("../../etc/passwd".to_owned()).is_err());
    assert!(matches!(
        project.read_file("src".to_owned()),
        Err(MobileError::NotAFile(_))
    ));

    // Above the inline limit the text comes through a stream.
    let big = project.read_file("big.txt".to_owned()).unwrap();
    assert_eq!(big.text.unwrap().len(), 700 << 10);
    // Not UTF-8: no text, but the size.
    let blob = project.read_file("blob.bin".to_owned()).unwrap();
    assert_eq!((blob.text, blob.size), (None, 4));

    let huge = std::fs::File::create(host.project.join("huge.bin")).unwrap();
    huge.set_len(MAX_FILE_BYTES + 1).unwrap();
    assert!(matches!(
        project.read_file("huge.bin".to_owned()),
        Err(MobileError::TooLarge { .. })
    ));
}

#[test]
fn ak8_a_failing_vault_stops_everything_and_says_so() {
    let host = start_host(true, false);
    let (vault, core) = core();
    *vault.refuse.lock().unwrap() = true;
    let e = core
        .clone()
        .begin_pairing(host.address(), host.code())
        .err()
        .unwrap();
    assert!(matches!(e, MobileError::Vault(_)), "{e}");
    assert!(e.to_string().contains("-25308"), "{e}");
}

#[test]
fn ak9_pairs_are_refused_twice_forgotten_and_unknown_hosts_named() {
    let host = start_host(true, false);
    let (_vault, core) = core();
    assert!(matches!(
        Arc::clone(&core).open_project(host.address(), host.folder()),
        Err(MobileError::NotPaired(_))
    ));
    pair(&core, &host);
    assert!(matches!(
        core.clone()
            .begin_pairing(host.address(), "ABCD".to_owned()),
        Err(MobileError::AlreadyPaired(_))
    ));
    assert!(core.forget_host(host.address()).unwrap());
    assert!(!core.forget_host(host.address()).unwrap());
    assert!(core.hosts().unwrap().is_empty());
}

/// A phone whose access the host has just withdrawn; its open project has lost its connection.
fn withdrawn() -> (Host, Arc<MobileCore>, Arc<RemoteProject>) {
    let host = start_host(true, false);
    let (_vault, core) = core();
    pair(&core, &host);
    let project = Arc::clone(&core)
        .open_project(host.address(), String::new())
        .unwrap();
    let store = Store::open_file(Side::Serve, &host.dir.path().join("state/remote")).unwrap();
    let device = store.devices().unwrap().remove(0);
    assert!(store.revoke(&device.fingerprint, "test").unwrap());
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while project.is_connected() {
        assert!(std::time::Instant::now() < end, "still connected");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    (host, core, project)
}

/// SPEC-0326 AK-78: a withdrawn device that connects again learns what probably happened.
#[test]
fn ak78_a_revoked_device_is_told_when_it_connects_again() {
    let (_host, _core, project) = withdrawn();
    let e = project.reconnect().unwrap_err();
    assert!(matches!(e, MobileError::Refused(_)), "{e:?}");
    assert!(
        e.to_string().contains("access was probably withdrawn"),
        "{e}"
    );
    // The host answers nobody for a while after a failure, so its key stays unproved.
    let e = project.reconnect().unwrap_err();
    assert!(
        matches!(e, MobileError::Refused(_) | MobileError::ChangedKey(_)),
        "{e:?}"
    );
    assert!(e.to_string().contains("withdrawn"), "{e}");
}

/// SPEC-0326 AK-78: the same when it opens the host's project anew.
#[test]
fn ak78_a_revoked_device_is_told_when_it_opens_the_host() {
    let (host, core, _project) = withdrawn();
    let e = core
        .open_project(host.address(), String::new())
        .err()
        .unwrap();
    assert!(matches!(e, MobileError::Refused(_)), "{e:?}");
}
