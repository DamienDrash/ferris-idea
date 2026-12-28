//! A locked keyring and the remote key store (`SPEC-0321` behaviour 20, AK-42), against the
//! stand-in of a Secret Service on a private bus.
#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::Ordering::SeqCst;

use ferris_idea_pairing::{Side, Store};

#[path = "../../../identity/src/platform/keyring_stand_in.rs"]
mod keyring_stand_in;
use keyring_stand_in::{Unlock, run_on_private_bus, serve};

#[test]
fn ak42_a_locked_keyring_opens_where_that_needs_nobody() {
    run_on_private_bus("locked_keyring::unlock_child");
}

#[test]
#[ignore = "started by ak42_a_locked_keyring_opens_where_that_needs_nobody on its private bus"]
fn unlock_child() {
    let Some((state, _served)) = serve() else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
    let dir = root.join("remote");
    for unlock in [Unlock::Prompts, Unlock::Refuses] {
        state.lock(unlock);
        let Err(e) = Store::open_secret_service(Side::Serve, &dir) else {
            panic!("opened a locked keyring");
        };
        let e = e.to_string();
        assert!(e.contains("is locked"), "{e}");
        assert!(e.contains("Unlock or start the keyring"), "{e}");
    }
    assert_eq!(state.asked.load(SeqCst), 2);

    // Opened at the start, and again when it was locked in between.
    state.lock(Unlock::Opens);
    let store = Store::open_secret_service(Side::Serve, &dir).unwrap();
    state.lock(Unlock::Opens);
    let _ = store.identity();
    assert_eq!(state.created.load(SeqCst), 1, "no key was made");

    // Locked for good: no new key, and no prompt.
    state.lock(Unlock::Prompts);
    let Err(e) = store.identity() else {
        panic!("an identity from a locked keyring");
    };
    assert!(e.to_string().contains("locked"), "{e}");
    assert_eq!(state.created.load(SeqCst), 1, "stored while locked");
    assert_eq!(state.prompted.load(SeqCst), 0, "a prompt was run");
    println!("locked child: done");
}
