//! The platform store over a fake `keyring` store: never the key store of the person running it.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use keyring::credential::{CredentialApi, CredentialBuilderApi};

use super::*;
use crate::{KeyRing, at_rest};

#[derive(Default)]
struct Shared {
    items: BTreeMap<(String, String), Vec<u8>>,
    locked: bool,
    forgets: bool,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Shared>>);

struct Item(Fake, (String, String));

fn locked() -> keyring::Error {
    keyring::Error::NoStorageAccess("the keychain is locked".into())
}

impl CredentialApi for Item {
    fn set_secret(&self, secret: &[u8]) -> keyring::Result<()> {
        let mut s = self.0.0.lock().unwrap();
        if s.locked {
            return Err(locked());
        }
        if !s.forgets {
            s.items.insert(self.1.clone(), secret.to_vec());
        }
        Ok(())
    }
    fn get_secret(&self) -> keyring::Result<Vec<u8>> {
        let s = self.0.0.lock().unwrap();
        if s.locked {
            return Err(locked());
        }
        s.items.get(&self.1).cloned().ok_or(keyring::Error::NoEntry)
    }
    fn delete_credential(&self) -> keyring::Result<()> {
        let mut s = self.0.0.lock().unwrap();
        if s.locked {
            return Err(locked());
        }
        let gone = s.items.remove(&self.1);
        gone.map(|_| ()).ok_or(keyring::Error::NoEntry)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl CredentialBuilderApi for Fake {
    fn build(
        &self,
        target: Option<&str>,
        service: &str,
        user: &str,
    ) -> keyring::Result<Box<Credential>> {
        assert_eq!(target, None);
        Ok(Box::new(Item(self.clone(), (service.into(), user.into()))))
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Fake {
    fn store(&self, dir: &Path) -> KeyRing {
        let keychain = Box::new(Keychain::new(Box::new(self.clone())));
        KeyRing::new(Arc::new(PlatformStore::over(keychain, dir).unwrap()))
    }
    fn accounts(&self) -> Vec<String> {
        let s = self.0.lock().unwrap();
        assert!(s.items.keys().all(|(service, _)| service == SERVICE));
        s.items.keys().map(|(_, account)| account.clone()).collect()
    }
}

/// `SPEC-0385` AK-27: keys survive a restart under the service and account of behaviour 40, and
/// a rotation removes the old one.
#[test]
fn keys_live_in_the_key_store_under_the_installation() {
    let state = tempfile::tempdir().unwrap();
    let dir = state.path().join("identity");
    let fake = Fake::default();
    let (version, kek) = fake.store(&dir).current().unwrap();
    assert_eq!(version, 1);
    let id = installation(&dir).unwrap();
    assert_eq!(
        fake.accounts(),
        [format!("{id}/kek-1"), format!("{id}/kek-current")]
    );
    let again = fake.store(&dir);
    assert_eq!(*again.current().unwrap().1, *kek);

    at_rest::write(&again, &dir.join("people.bin"), "people", true, b"x").unwrap();
    assert_eq!(at_rest::rotate(&again, &dir, &[]).unwrap(), 2);
    assert!(!fake.accounts().contains(&format!("{id}/kek-1")));
    let plain = at_rest::read(&fake.store(&dir), &dir.join("people.bin"), "people", true);
    assert_eq!(plain.unwrap().unwrap().as_slice(), b"x");
}

/// AK-27: two state folders of one account do not share keys or counters; a folder restored from
/// a backup still meets its own counter.
#[test]
fn state_folders_do_not_share_keys() {
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let fake = Fake::default();
    let (a, b) = (fake.store(one.path()), fake.store(two.path()));
    let file = |d: &tempfile::TempDir| d.path().join("people.bin");
    for text in [b"a1", b"a2", b"a3"] {
        at_rest::write(&a, &file(&one), "people", true, text).unwrap();
    }
    at_rest::write(&b, &file(&two), "people", true, b"b1").unwrap();
    at_rest::rotate(&a, one.path(), &[]).unwrap();
    let read = |k: &KeyRing, d| at_rest::read(k, &file(d), "people", true);
    assert_eq!(read(&b, &two).unwrap().unwrap().as_slice(), b"b1");
    assert_ne!(*a.current().unwrap().1, *b.current().unwrap().1);

    let backup = std::fs::read(file(&one)).unwrap();
    at_rest::write(&a, &file(&one), "people", true, b"a4").unwrap();
    std::fs::write(file(&one), backup).unwrap();
    let err = read(&fake.store(one.path()), &one).unwrap_err();
    assert!(matches!(err, IdentityError::Rollback(_)), "{err}");
}

/// AK-27: a locked store is an error, never "no key" (which would make a new one), and a store
/// that loses what it was given is found at once.
#[test]
fn a_locked_or_forgetful_key_store_is_an_error() {
    let state = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let ring = fake.store(state.path());
    ring.current().unwrap();
    fake.0.lock().unwrap().locked = true;
    let err = ring.current().err().unwrap().to_string();
    assert!(err.contains("unlock it"), "{err}");
    assert!(ring.delete(1).is_err());
    fake.0.lock().unwrap().locked = false;
    assert_eq!(fake.accounts().len(), 2, "nothing was created or removed");
    ring.delete(9).unwrap();

    let forgets = Fake::default();
    forgets.0.lock().unwrap().forgets = true;
    let other = tempfile::tempdir().unwrap();
    let err = forgets.store(other.path()).current().err().unwrap();
    assert!(err.to_string().contains("was not stored"), "{err}");
}

/// Behaviour 40 v3: an identity folder with data but without its id, or with a damaged one, is
/// refused instead of getting new keys.
#[test]
fn a_missing_or_damaged_installation_id_is_refused() {
    let state = tempfile::tempdir().unwrap();
    let id = installation(state.path()).unwrap();
    assert_eq!(installation(state.path()).unwrap(), id);
    let path = state.path().join(INSTALLATION);
    std::fs::write(&path, "../../other").unwrap();
    assert!(installation(state.path()).is_err());
    std::fs::remove_file(&path).unwrap();
    std::fs::write(state.path().join("people.bin"), b"x").unwrap();
    let err = installation(state.path()).unwrap_err().to_string();
    assert!(err.contains("people.bin"), "{err}");
    assert!(!path.exists());
}
