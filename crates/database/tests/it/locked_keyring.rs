//! A locked keyring and database passwords (`SPEC-0008` behaviours 20 and 21, AK-22, AK-23),
//! against the stand-in of a Secret Service on a private bus.
#![cfg(target_os = "linux")]

use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

use ferris_idea_database::{
    KeyringPrompt, MemoryStore, Secret, SecretError, SecretRef, SecretServiceStore, SecretStore,
    SystemStore,
};

#[path = "../../../identity/src/platform/keyring_stand_in.rs"]
mod keyring_stand_in;
use keyring_stand_in::{Unlock, run_on_private_bus, serve};

#[test]
fn ak22_a_locked_keyring_opens_where_that_needs_nobody() {
    run_on_private_bus("locked_keyring::unlock_child");
}

#[test]
#[ignore = "started by ak22_a_locked_keyring_opens_where_that_needs_nobody on its private bus"]
fn unlock_child() {
    let Some((state, _served)) = serve() else {
        return;
    };
    let legacy = MemoryStore::default();
    let store = SecretServiceStore::with_legacy(&legacy);
    let r = SecretRef {
        service: "ferris-idea-selftest".into(),
        account: "locked".into(),
    };

    // Opened without anybody, before each of two calls.
    for _ in 0..2 {
        state.lock(Unlock::Opens);
        assert!(store.get(&r).unwrap().is_none());
    }
    state.lock(Unlock::Opens);
    store.set(&r, &Secret::new("hunter2")).unwrap();
    assert_eq!(state.created.load(SeqCst), 1);

    // A prompt or a refusal: locked, not missing, and nothing is stored.
    for unlock in [Unlock::Prompts, Unlock::Refuses] {
        state.lock(unlock);
        for e in [
            store.get(&r).unwrap_err(),
            store.set(&r, &Secret::new("hunter2")).unwrap_err(),
            store.delete(&r).unwrap_err(),
        ] {
            let e = e.to_string();
            assert!(e.contains("the keyring is locked"), "{e}");
            assert!(e.contains("unlock it, then Retry"), "{e}");
            assert!(!e.contains("hunter2"), "{e}");
        }
    }
    assert_eq!(state.created.load(SeqCst), 1, "stored while locked");
    assert_eq!(state.prompted.load(SeqCst), 0, "a prompt was run");
    assert_eq!(state.dismissed.load(SeqCst), 3);

    // A password still in the kernel keyring is given meanwhile.
    legacy.set(&r, &Secret::new("session")).unwrap();
    assert_eq!(store.get(&r).unwrap().unwrap().expose(), "session");
    println!("locked child: done");
}

/// AK-23: the service's own prompt runs with the permission of a press, once, and never without.
#[test]
fn ak23_the_prompt_runs_after_a_press_and_never_without() {
    run_on_private_bus("locked_keyring::prompt_child");
}

#[test]
#[ignore = "started by ak23_the_prompt_runs_after_a_press_and_never_without on its private bus"]
fn prompt_child() {
    let Some((state, _served)) = serve() else {
        return;
    };
    let r = SecretRef {
        service: "ferris-idea-selftest".into(),
        account: "prompt".into(),
    };
    let store = |prompt: &KeyringPrompt| {
        SecretServiceStore::with_legacy(MemoryStore::default()).asking(prompt.clone())
    };
    let secret = Secret::new("hunter2");
    let locked = |e: SecretError| {
        let e = e.to_string();
        assert!(e.contains("the keyring is locked"), "{e}");
        assert!(!e.contains("hunter2"), "{e}");
    };
    let prompted = |n: usize| assert_eq!(state.prompted.load(SeqCst), n, "prompts run");

    // Without a press, as agents and background work ask: never run.
    state.lock(Unlock::Prompts);
    assert!(!KeyringPrompt::default().is_allowed());
    locked(
        store(&KeyringPrompt::default())
            .set(&r, &secret)
            .unwrap_err(),
    );
    locked(SystemStore.set(&r, &secret).unwrap_err());
    locked(SystemStore.get(&r).unwrap_err());
    prompted(0);

    // Dismissed or not shown: locked, nothing stored, and one press opens one prompt.
    for (i, unlock) in [Unlock::PromptIsDismissed, Unlock::PromptFails]
        .into_iter()
        .enumerate()
    {
        state.lock(unlock);
        let press = KeyringPrompt::after_press();
        let start = Instant::now();
        locked(store(&press).set(&r, &secret).unwrap_err());
        locked(store(&press).get(&r).unwrap_err());
        prompted(i + 1);
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "waited for nothing"
        );
    }

    // Nobody answers: dismissed at the time limit.
    state.lock(Unlock::PromptWaits);
    let dismissed = state.dismissed.load(SeqCst);
    let press = KeyringPrompt::after_press_within(Duration::from_millis(200));
    locked(store(&press).set(&r, &secret).unwrap_err());
    prompted(3);
    assert_eq!(state.dismissed.load(SeqCst), dismissed + 1);

    // While a prompt is open a second press starts none and an operation without one is locked at
    // once; closing the dialog ends the wait and dismisses the prompt.
    let (first, second) = (KeyringPrompt::after_press(), KeyringPrompt::after_press());
    std::thread::scope(|scope| {
        let one = scope.spawn(|| store(&first).set(&r, &secret));
        while state.prompted.load(SeqCst) < 4 {
            std::thread::sleep(Duration::from_millis(5));
        }
        let two = scope.spawn(|| store(&second).get(&r));
        locked(store(&KeyringPrompt::default()).get(&r).unwrap_err());
        second.withdraw();
        locked(two.join().unwrap().unwrap_err());
        assert!(first.is_open() && !second.is_open());
        first.withdraw();
        locked(one.join().unwrap().unwrap_err());
        assert!(!first.is_open());
    });
    prompted(4);
    assert_eq!(state.created.load(SeqCst), 0, "stored while locked");
    // Taken back before it was used.
    locked(store(&first).get(&r).unwrap_err());
    prompted(4);

    // Opened by the prompt: stored, and read after the keyring was locked again.
    state.lock(Unlock::Prompts);
    SystemStore::asking(KeyringPrompt::after_press())
        .set(&r, &secret)
        .unwrap();
    prompted(5);
    state.lock(Unlock::Prompts);
    let read = store(&KeyringPrompt::after_press()).get(&r).unwrap();
    assert_eq!(read.unwrap().expose(), "hunter2");
    prompted(6);
    println!("locked child: done");
}
