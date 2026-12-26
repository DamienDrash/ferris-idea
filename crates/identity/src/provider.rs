//! Which key provider a server uses (`SPEC-0385` behaviour 40): the platform key store where there
//! is one, a systemd credential on a server without a session bus, the key file only behind
//! `identity.allow_key_file` and only without either. A provider that exists but fails is an
//! error; nothing falls back to a weaker one. The caller ends with status
//! [`EXIT_NO_KEY_STORE`] then.

use std::path::Path;
use std::sync::Arc;

use crate::keys::KeyProvider;
use crate::platform::PlatformStore;
use crate::{IdentityError, KeyRing};

/// The exit status of `serve` when no key provider is available (`EX_CONFIG`).
pub const EXIT_NO_KEY_STORE: i32 = 78;

/// The folder of the identity data in the state folder (behaviour 46).
pub const DIR: &str = "identity";

/// The keys of a server.
pub struct Opened {
    /// The keys.
    pub keys: KeyRing,
    /// What the start line must say when the provider is a weaker one.
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    Platform,
    Credential,
    /// Refuses itself without `identity.allow_key_file`.
    KeyFile,
}

/// What the machine offers.
#[derive(Debug, Clone, Copy)]
struct Machine {
    /// A debug build on Unix: started by tests, it never reaches the key store of the person
    /// running them (as the keys of `SPEC-0321`).
    debug: bool,
    /// macOS or Windows, which always have a key store.
    keychain: bool,
    /// A session bus, so a Secret Service may exist.
    session_bus: bool,
    /// `$CREDENTIALS_DIRECTORY` holds a key of ours.
    credential: bool,
}

impl Machine {
    fn here() -> Self {
        Self {
            debug: cfg!(all(debug_assertions, unix)),
            keychain: cfg!(any(target_os = "macos", windows)),
            session_bus: std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some(),
            #[cfg(unix)]
            credential: crate::credentials::present(),
            #[cfg(not(unix))]
            credential: false,
        }
    }

    fn choice(self) -> Choice {
        if self.debug {
            Choice::KeyFile
        } else if self.keychain || self.session_bus {
            Choice::Platform
        } else if self.credential {
            Choice::Credential
        } else {
            Choice::KeyFile
        }
    }
}

/// The keys of the server with the state folder `state`.
pub fn open(state: &Path, allow_key_file: bool) -> Result<Opened, IdentityError> {
    let machine = Machine::here();
    let mut warning = None;
    let provider: Arc<dyn KeyProvider> = match machine.choice() {
        Choice::Platform => Arc::new(PlatformStore::open(&state.join(DIR))?),
        #[cfg(unix)]
        Choice::Credential => Arc::new(crate::credentials::CredentialProvider::of_unit(state)?),
        #[cfg(unix)]
        Choice::KeyFile => {
            let file =
                crate::keyfile::KeyFileProvider::open(state, allow_key_file || machine.debug)?;
            warning = Some(file.start_warning());
            Arc::new(file)
        }
        #[cfg(not(unix))]
        Choice::Credential | Choice::KeyFile => {
            return Err(IdentityError::KeyStore(format!(
                "no key store (identity.allow_key_file = {allow_key_file} needs Unix file modes)"
            )));
        }
    };
    let keys = KeyRing::new(provider);
    // A locked or unreachable store is found at the start, not at the first sign-in.
    keys.current_version()?;
    Ok(Opened { keys, warning })
}

/// Whether a server ever kept data under keys in the state folder `state` (behaviour 46f).
pub fn in_use(state: &Path) -> bool {
    [DIR, "identity-keys"]
        .iter()
        .any(|d| std::fs::symlink_metadata(state.join(d)).is_ok())
}

/// Refuses anyone but the owner of the state folder `state`, root included (behaviour 53), and a
/// folder that is not there. On Windows the folder's owner-only access list decides instead.
pub fn check_owner(state: &Path) -> Result<(), IdentityError> {
    let meta = std::fs::metadata(state).map_err(|e| {
        IdentityError::Refused(format!("the state folder {}: {e}", state.display()))
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        check_uid(state, meta.uid(), nix::unistd::geteuid().as_raw())?;
    }
    if !meta.is_dir() {
        let what = format!("{} is not a folder", state.display());
        return Err(IdentityError::Refused(what));
    }
    Ok(())
}

#[cfg(unix)]
fn check_uid(state: &Path, owner: u32, user: u32) -> Result<(), IdentityError> {
    if owner == user {
        return Ok(());
    }
    Err(IdentityError::Refused(format!(
        "only the owner of {} (user id {owner}) may do this, not user id {user}",
        state.display()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0385` AK-27: the order of behaviour 40; a weaker provider is never taken while a
    /// stronger one exists.
    #[test]
    fn the_strongest_provider_is_chosen() {
        let server = Machine {
            debug: false,
            keychain: false,
            session_bus: false,
            credential: false,
        };
        assert_eq!(server.choice(), Choice::KeyFile);
        let credential = Machine {
            credential: true,
            ..server
        };
        assert_eq!(credential.choice(), Choice::Credential);
        for stronger in [
            Machine {
                session_bus: true,
                ..credential
            },
            Machine {
                keychain: true,
                ..credential
            },
        ] {
            assert_eq!(stronger.choice(), Choice::Platform, "{stronger:?}");
        }
    }

    /// Debug builds keep their keys in the state folder, so no test reaches a real key store.
    #[cfg(all(unix, debug_assertions))]
    #[test]
    fn a_debug_build_never_reaches_the_key_store() {
        let state = tempfile::tempdir().unwrap();
        let opened = open(state.path(), false).unwrap();
        assert!(opened.keys.provider_name().contains("key file"));
        assert!(opened.warning.is_some());
        let (_, kek) = opened.keys.current().unwrap();
        assert!(state.path().join("identity-keys/kek-1").exists());
        let again = open(state.path(), false).unwrap();
        assert_eq!(*again.keys.current().unwrap().1, *kek);
    }

    /// `SPEC-0385` AK-33: the owner of the state folder and nobody else, root included; a folder
    /// that is not there is not made.
    #[cfg(unix)]
    #[test]
    fn only_the_owner_of_the_state_folder_is_let_in() {
        let state = tempfile::tempdir().unwrap();
        check_owner(state.path()).unwrap();
        let missing = state.path().join("typo");
        assert!(check_owner(&missing).is_err());
        assert!(!missing.exists());
        let file = state.path().join("file");
        std::fs::write(&file, "").unwrap();
        assert!(check_owner(&file).is_err());
        check_uid(state.path(), 501, 501).unwrap();
        for other in [502, 0] {
            let e = check_uid(state.path(), 501, other).unwrap_err().to_string();
            assert!(e.contains("only the owner"), "{e}");
        }
    }
}
