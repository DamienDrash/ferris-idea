//! The systemd credential provider (`SPEC-0385` behaviour 40) for Linux servers without a session
//! bus: KEKs are read from `$CREDENTIALS_DIRECTORY/ferris-idea-identity-kek-<n>`, files of
//! exactly 32 bytes owned by the service user with mode 0400 or 0600, in a folder nobody else may
//! write. The provider cannot create or delete keys: the administrator supplies version n+1 and
//! removes version n. Its other items (counters, the audit anchor) go to `state`.

use std::fs;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use zeroize::Zeroizing;

use crate::IdentityError;
use crate::keys::{KeyProvider, KeyRing, MemoryProvider};
use crate::unit_state::{self, UnitState};

/// The environment variable systemd sets.
pub const ENV: &str = "CREDENTIALS_DIRECTORY";
/// The credential names' prefix.
pub const PREFIX: &str = "ferris-idea-identity-kek-";

/// Whether systemd gave this unit a KEK of ours. A folder that cannot be read counts as one, so
/// that opening it names the reason instead of passing over it.
pub fn present() -> bool {
    std::env::var_os(ENV).is_some_and(|dir| holds_a_key(Path::new(&dir)))
}

fn holds_a_key(dir: &Path) -> bool {
    fs::read_dir(dir).map_or(true, |entries| {
        entries
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().starts_with(PREFIX))
    })
}

fn refuse(what: String) -> IdentityError {
    IdentityError::KeyStore(format!("systemd credential: {what}"))
}

/// KEKs from systemd credentials, other items in `state`.
pub struct CredentialProvider {
    dir: PathBuf,
    state: Arc<dyn KeyProvider>,
}

impl CredentialProvider {
    /// The provider of this systemd unit for the server with the state folder `server`: keys from
    /// `$CREDENTIALS_DIRECTORY`, the other items in `$STATE_DIRECTORY` ([`UnitState`]). An error
    /// names what is missing.
    pub fn of_unit(server: &Path) -> Result<Self, IdentityError> {
        let dir = |name: &str, setting: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .ok_or_else(|| {
                    refuse(format!(
                        "`{name}` is not set (no `{setting}=` for the unit)"
                    ))
                })
        };
        let credentials = dir(ENV, "LoadCredential")?;
        let unit = dir(unit_state::ENV, "StateDirectory")?;
        // Several state directories are joined with colons; the first is ours.
        let unit = std::env::split_paths(&unit).next().unwrap_or_default();
        Self::sealed(Path::new(&credentials), &unit, server)
    }

    /// The provider with the keys of `credentials` and its other items sealed in `unit`.
    pub fn sealed(credentials: &Path, unit: &Path, server: &Path) -> Result<Self, IdentityError> {
        // Only the keys are read through this one; its empty item store is never written.
        let only_keys = Self::open(credentials, Arc::new(MemoryProvider::default()))?;
        let state = UnitState::open(unit, server, KeyRing::new(Arc::new(only_keys)))?;
        Self::open(credentials, Arc::new(state))
    }

    /// The provider of `dir`, checked: a real folder nobody but its owner may write, holding at
    /// least one KEK.
    pub fn open(dir: &Path, state: Arc<dyn KeyProvider>) -> Result<Self, IdentityError> {
        let meta =
            fs::symlink_metadata(dir).map_err(|e| refuse(format!("{}: {e}", dir.display())))?;
        if !meta.is_dir() {
            return Err(refuse(format!("{} is not a folder", dir.display())));
        }
        if meta.mode() & 0o022 != 0 {
            return Err(refuse(format!("{} is writable by others", dir.display())));
        }
        let p = Self {
            dir: dir.to_owned(),
            state,
        };
        if p.versions()?.is_empty() {
            return Err(refuse(format!(
                "no credential `{PREFIX}<n>` in {}",
                dir.display()
            )));
        }
        Ok(p)
    }

    fn versions(&self) -> Result<Vec<u32>, IdentityError> {
        let entries = fs::read_dir(&self.dir).map_err(|e| refuse(e.to_string()))?;
        let mut v: Vec<u32> = entries
            .filter_map(Result::ok)
            .filter_map(|e| e.file_name().to_str()?.strip_prefix(PREFIX)?.parse().ok())
            .filter(|n| *n > 0)
            .collect();
        v.sort_unstable();
        Ok(v)
    }

    fn read_kek(&self, version: &str) -> Result<Option<Zeroizing<Vec<u8>>>, IdentityError> {
        let path = self.dir.join(format!("{PREFIX}{version}"));
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(refuse(e.to_string())),
        };
        let name = path.display();
        if !meta.is_file() {
            return Err(refuse(format!("{name} is not a plain file")));
        }
        if meta.uid() != nix::unistd::geteuid().as_raw() {
            return Err(refuse(format!("{name} is not owned by the service user")));
        }
        if !matches!(meta.mode() & 0o7777, 0o400 | 0o600) {
            return Err(refuse(format!("{name} must have mode 0400 or 0600")));
        }
        let mut file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(nix::libc::O_NOFOLLOW)
            .open(&path)
            .map_err(|e| refuse(format!("{name}: {e}")))?;
        let mut key = Zeroizing::new(Vec::with_capacity(33));
        file.by_ref()
            .take(33)
            .read_to_end(&mut key)
            .map_err(|e| refuse(format!("{name}: {e}")))?;
        if key.len() != 32 {
            return Err(refuse(format!("{name} must hold exactly 32 bytes")));
        }
        Ok(Some(key))
    }
}

impl KeyProvider for CredentialProvider {
    fn name(&self) -> String {
        "systemd credential".into()
    }

    fn get(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
        if item == "kek-current" {
            let last = self.versions().map_err(|e| e.to_string())?.pop();
            return Ok(last.map(|n| Zeroizing::new(n.to_string().into_bytes())));
        }
        match item.strip_prefix("kek-") {
            Some(v) if v.parse::<u32>().is_ok() => self.read_kek(v).map_err(|e| e.to_string()),
            _ => self.state.get(item),
        }
    }

    fn put(&self, item: &str, value: &[u8]) -> Result<(), String> {
        if item.starts_with("kek-") {
            return Err(
                "systemd credential: keys are supplied by the administrator; \
                        add the next `ferris-idea-identity-kek-<n>` to the unit"
                    .into(),
            );
        }
        self.state.put(item, value)
    }

    fn makes_keys(&self) -> bool {
        false
    }

    fn delete(&self, item: &str) -> Result<(), String> {
        if item.starts_with("kek-") {
            return Err(
                "systemd credential: the administrator removes old keys from the unit".into(),
            );
        }
        self.state.delete(item)
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;
    use crate::at_rest;

    fn dir_with(keys: &[(u32, usize, u32)]) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        fs::set_permissions(d.path(), fs::Permissions::from_mode(0o700)).unwrap();
        for (n, len, mode) in keys {
            let p = d.path().join(format!("{PREFIX}{n}"));
            fs::write(&p, vec![*n as u8; *len]).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(*mode)).unwrap();
        }
        d
    }

    fn state() -> Arc<MemoryProvider> {
        Arc::new(MemoryProvider::default())
    }

    /// `SPEC-0385` AK-22: keys are read, checked and never written.
    #[test]
    fn keys_come_from_checked_credential_files() {
        let d = dir_with(&[(1, 32, 0o400), (2, 32, 0o600)]);
        let s = state();
        let p = Arc::new(CredentialProvider::open(d.path(), s.clone()).unwrap());
        let ring = KeyRing::new(p.clone());
        assert_eq!(ring.current_version().unwrap(), Some(2));
        assert_eq!(*ring.kek(1).unwrap(), [1u8; 32]);
        assert_eq!(*ring.current().unwrap().1, [2u8; 32]);
        assert!(ring.kek(3).is_err());
        assert!(
            p.put("kek-3", &[0; 32])
                .unwrap_err()
                .contains("administrator")
        );
        assert!(p.delete("kek-1").is_err());
        p.put("counter-people", b"7").unwrap();
        assert_eq!(
            s.items(),
            ["counter-people"],
            "other items go to the state provider"
        );
        assert_eq!(p.get("counter-people").unwrap().unwrap().as_slice(), b"7");
    }

    /// AK-22: what is missing or unsafe is refused and named.
    #[test]
    fn unsafe_or_missing_credentials_are_refused() {
        let missing = tempfile::tempdir().unwrap();
        let err = CredentialProvider::open(&missing.path().join("none"), state())
            .err()
            .unwrap();
        assert!(err.to_string().contains("none"), "{err}");
        let empty = dir_with(&[]);
        let err = CredentialProvider::open(empty.path(), state())
            .err()
            .unwrap();
        assert!(err.to_string().contains("no credential"), "{err}");

        let open = dir_with(&[(1, 32, 0o400)]);
        fs::set_permissions(open.path(), fs::Permissions::from_mode(0o777)).unwrap();
        let err = CredentialProvider::open(open.path(), state())
            .err()
            .unwrap();
        assert!(err.to_string().contains("writable by others"), "{err}");

        for (len, mode, why) in [
            (32, 0o644, "mode"),
            (32, 0o460, "mode"),
            (31, 0o400, "32 bytes"),
            (64, 0o400, "32 bytes"),
        ] {
            let d = dir_with(&[(1, len, mode)]);
            let p = CredentialProvider::open(d.path(), state()).unwrap();
            let err = KeyRing::new(Arc::new(p)).kek(1).unwrap_err();
            assert!(err.to_string().contains(why), "{mode:o}/{len}: {err}");
        }
        let d = dir_with(&[(1, 32, 0o400)]);
        symlink(
            d.path().join(format!("{PREFIX}1")),
            d.path().join(format!("{PREFIX}2")),
        )
        .unwrap();
        let p = CredentialProvider::open(d.path(), state()).unwrap();
        let err = KeyRing::new(Arc::new(p)).kek(2).unwrap_err();
        assert!(err.to_string().contains("not a plain file"), "{err}");
    }

    /// `SPEC-0385` AK-28: counters survive a restart and a new key, and a state folder restored
    /// alone is still found to be older.
    #[test]
    fn the_other_items_lie_sealed_in_the_units_state_directory() {
        let credentials = dir_with(&[(1, 32, 0o400)]);
        let (unit, server) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let ring = |c: &tempfile::TempDir| {
            CredentialProvider::sealed(c.path(), unit.path(), server.path())
                .map(|p| KeyRing::new(Arc::new(p)))
        };
        let people = server.path().join("people.bin");
        let keys = ring(&credentials).unwrap();
        at_rest::write(&keys, &people, "people", true, b"one").unwrap();
        let backup = fs::read(&people).unwrap();
        at_rest::write(&keys, &people, "people", true, b"two").unwrap();

        let file = unit.path().join(unit_state::FILE);
        let sealed = fs::read(&file).unwrap();
        assert!(!sealed.windows(14).any(|w| w == b"counter-people"));
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o600);

        // The administrator adds key 2, the server starts once, then key 1 goes.
        let both = dir_with(&[(1, 32, 0o400), (2, 32, 0o400)]);
        ring(&both).unwrap();
        let new = dir_with(&[(2, 32, 0o400)]);
        let keys = ring(&new).unwrap();
        assert_eq!(keys.counter("people").unwrap(), 2);

        fs::write(&people, backup).unwrap();
        let err = at_rest::read(&ring(&both).unwrap(), &people, "people", true).unwrap_err();
        assert!(matches!(err, IdentityError::Rollback(_)), "{err}");

        let mut broken = fs::read(&file).unwrap();
        *broken.last_mut().unwrap() ^= 1;
        fs::write(&file, broken).unwrap();
        assert!(ring(&both).is_err(), "a changed file is refused");
    }

    /// AK-28: the unit's state directory must not lie in the folder whose age it proves.
    #[test]
    fn a_state_directory_inside_the_state_folder_is_refused() {
        let credentials = dir_with(&[(1, 32, 0o400)]);
        let server = tempfile::tempdir().unwrap();
        let inside = server.path().join("unit");
        fs::create_dir(&inside).unwrap();
        for unit in [server.path(), &inside] {
            let err = CredentialProvider::sealed(credentials.path(), unit, server.path());
            let err = err.err().unwrap().to_string();
            assert!(err.contains("StateDirectory="), "{err}");
        }
        assert!(holds_a_key(credentials.path()));
        assert!(!holds_a_key(server.path()));
    }
}
