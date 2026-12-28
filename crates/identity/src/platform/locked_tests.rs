//! A keyring that is locked while the store is in use, or at the start (`SPEC-0321` behaviour 20),
//! against the stand-in of a Secret Service on a private bus.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;

use super::PlatformStore;
use super::keyring_stand_in::{Unlock, run_on_private_bus, serve};
use crate::{KeyProvider, KeyRing};

#[test]
fn a_locked_keyring_is_not_an_empty_one() {
    run_on_private_bus("platform::locked_tests::locked_child");
}

#[test]
#[ignore = "started by a_locked_keyring_is_not_an_empty_one on its private bus"]
fn locked_child() {
    let Some((state, _served)) = serve() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(PlatformStore::open(dir.path()).unwrap());
    // Open and empty: nothing is stored yet.
    assert!(store.get("kek-current").unwrap().is_none());

    // Locked after the start: the same empty answer means nothing, so no key is made that would
    // replace the one in the keyring, and nothing counts as removed.
    state.locked.store(true, SeqCst);
    assert!(store.get("kek-current").unwrap_err().contains("locked"));
    assert!(store.delete("kek-1").unwrap_err().contains("locked"));
    assert!(KeyRing::new(store.clone()).current().is_err());
    assert_eq!(state.created.load(SeqCst), 0, "a new key was stored");

    // Unlocked again, the next try is answered.
    state.locked.store(false, SeqCst);
    assert!(store.get("kek-current").unwrap().is_none());
    println!("locked child: done");
}

/// SPEC-0321 AK-42: a keyring that opens without the person is opened, at the start and between
/// two calls; one that wants a prompt or refuses stays locked, and the prompt is never run.
#[test]
fn a_locked_keyring_opens_where_that_needs_nobody() {
    run_on_private_bus("platform::locked_tests::unlock_child");
}

#[test]
#[ignore = "started by a_locked_keyring_opens_where_that_needs_nobody on its private bus"]
fn unlock_child() {
    let Some((state, _served)) = serve() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    for unlock in [Unlock::Prompts, Unlock::Refuses] {
        state.lock(unlock);
        let Err(e) = PlatformStore::open(dir.path()) else {
            panic!("opened a locked keyring");
        };
        let e = e.to_string();
        assert!(e.contains("is locked; unlock it"), "{e}");
    }
    assert_eq!(state.asked.load(SeqCst), 2);
    assert_eq!(state.dismissed.load(SeqCst), 1);

    state.lock(Unlock::Opens);
    let store = PlatformStore::open(dir.path()).unwrap();
    assert!(store.get("kek-current").unwrap().is_none());
    state.lock(Unlock::Opens);
    assert!(store.get("kek-current").unwrap().is_none());
    // The stand-in keeps nothing, so reading back fails; the item did reach it.
    state.lock(Unlock::Opens);
    let _ = store.put("kek-1", &[7; 32]);
    assert_eq!(state.created.load(SeqCst), 1);

    state.lock(Unlock::Prompts);
    assert!(store.get("kek-current").unwrap_err().contains("locked"));
    assert!(store.put("kek-1", &[7; 32]).unwrap_err().contains("locked"));
    assert!(store.delete("kek-1").unwrap_err().contains("locked"));
    assert_eq!(state.created.load(SeqCst), 1, "stored while locked");
    assert_eq!(state.prompted.load(SeqCst), 0, "a prompt was run");
    println!("locked child: done");
}
