//! The key file provider (`SPEC-0385` behaviour 40 v2, PO-STATUS question 58 b): only behind the
//! named loosening key `identity.allow_key_file` and only where neither a key store nor a systemd
//! credential exists, the KEKs and the other items live in owner-only files as in ADR-0025 §3a:
//! folder `identity-keys` 0700, files 0600, owner the service user, checked on the open
//! descriptor without following links, never repaired.

use std::fs;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

use crate::keys::KeyProvider;
use crate::{IdentityError, private};

/// The folder in the state folder.
pub const DIR: &str = "identity-keys";
/// The largest item read.
const MAX_ITEM: u64 = 64 * 1024;

fn refuse(what: String) -> IdentityError {
    IdentityError::KeyStore(format!("key file: {what}"))
}

fn check(meta: &fs::Metadata, path: &Path, dir: bool) -> Result<(), IdentityError> {
    let name = path.display();
    if meta.file_type().is_symlink() {
        return Err(refuse(format!("{name} is a link; it is not followed")));
    }
    if dir != meta.is_dir() || (!dir && !meta.is_file()) {
        return Err(refuse(format!(
            "{name} is not a plain {}",
            if dir { "folder" } else { "file" }
        )));
    }
    if meta.uid() != nix::unistd::geteuid().as_raw() {
        return Err(refuse(format!("{name} is not owned by the service user")));
    }
    if meta.mode() & 0o077 != 0 {
        let want = if dir { "0700" } else { "0600" };
        return Err(refuse(format!(
            "{name} is open to others; it must have mode {want} (not repaired)"
        )));
    }
    Ok(())
}

/// KEKs and items in owner-only files.
pub struct KeyFileProvider {
    dir: PathBuf,
}

impl KeyFileProvider {
    /// The provider in `<state>/identity-keys`; refused unless `allow_key_file` (the configuration's
    /// `identity.allow_key_file`) is set.
    pub fn open(state: &Path, allow_key_file: bool) -> Result<Self, IdentityError> {
        if !allow_key_file {
            return Err(refuse(
                "no key store and no systemd credential; `identity.allow_key_file = true` would \
                 keep the key in an owner-only file on the same disk (weaker, off by default)"
                    .into(),
            ));
        }
        let dir = state.join(DIR);
        match fs::symlink_metadata(&dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                private::create_dir_all(&dir).map_err(|e| refuse(e.to_string()))?
            }
            Err(e) => return Err(refuse(e.to_string())),
            Ok(m) => check(&m, &dir, true)?,
        }
        Ok(Self { dir })
    }

    /// The warning of the start line.
    pub fn start_warning(&self) -> String {
        format!(
            "weaker setting: the identity key lies in {} on the same disk as the data it protects \
             (identity.allow_key_file)",
            self.dir.display()
        )
    }

    fn path(&self, item: &str) -> Result<PathBuf, String> {
        let ok = !item.is_empty()
            && item.len() <= 64
            && item
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !ok {
            return Err(format!("key file: {item:?} is not an item name"));
        }
        let meta = fs::symlink_metadata(&self.dir).map_err(|e| e.to_string())?;
        check(&meta, &self.dir, true).map_err(|e| e.to_string())?;
        Ok(self.dir.join(item))
    }
}

impl KeyProvider for KeyFileProvider {
    fn name(&self) -> String {
        "key file (identity.allow_key_file)".into()
    }

    fn get(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
        let path = self.path(item)?;
        let mut file = match fs::OpenOptions::new()
            .read(true)
            .custom_flags(nix::libc::O_NOFOLLOW)
            .open(&path)
        {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("key file: {}: {e}", path.display())),
        };
        let meta = file.metadata().map_err(|e| e.to_string())?;
        check(&meta, &path, false).map_err(|e| e.to_string())?;
        let mut out = Zeroizing::new(Vec::new());
        file.by_ref()
            .take(MAX_ITEM)
            .read_to_end(&mut out)
            .map_err(|e| e.to_string())?;
        Ok(Some(out))
    }

    fn put(&self, item: &str, value: &[u8]) -> Result<(), String> {
        let path = self.path(item)?;
        private::replace(&path, value).map_err(|e| format!("key file: {e}"))
    }

    fn delete(&self, item: &str) -> Result<(), String> {
        let path = self.path(item)?;
        match fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::sync::Arc;

    use super::*;
    use crate::KeyRing;

    /// `SPEC-0385` AK-26: off by default; with the key, owner-only files and every unsafe case refused.
    #[test]
    fn the_key_file_is_a_named_key_off_by_default() {
        let state = tempfile::tempdir().unwrap();
        let err = KeyFileProvider::open(state.path(), false)
            .err()
            .unwrap()
            .to_string();
        assert!(
            err.contains("identity.allow_key_file") && err.contains("off by default"),
            "{err}"
        );
        assert!(
            !state.path().join(DIR).exists(),
            "nothing is created without the key"
        );

        let p = Arc::new(KeyFileProvider::open(state.path(), true).unwrap());
        assert!(p.start_warning().contains("identity.allow_key_file"));
        let ring = KeyRing::new(p.clone());
        let (v, kek) = ring.current().unwrap();
        assert_eq!(v, 1);
        assert_eq!(*ring.kek(1).unwrap(), *kek);
        let dir = state.path().join(DIR);
        let mode = |p: &Path| fs::metadata(p).unwrap().mode() & 0o777;
        assert_eq!((mode(&dir), mode(&dir.join("kek-1"))), (0o700, 0o600));
        assert!(p.put("../escape", b"x").is_err() && p.get("KEK-1").is_err());
        p.delete("kek-9").unwrap();

        fs::set_permissions(dir.join("kek-1"), fs::Permissions::from_mode(0o644)).unwrap();
        let err = ring.kek(1).unwrap_err().to_string();
        assert!(err.contains("open to others"), "{err}");
        assert_eq!(mode(&dir.join("kek-1")), 0o644, "never repaired");
        fs::set_permissions(dir.join("kek-1"), fs::Permissions::from_mode(0o600)).unwrap();

        symlink(dir.join("kek-1"), dir.join("kek-2")).unwrap();
        assert!(ring.kek(2).is_err(), "a link is not followed");

        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(ring.kek(1).is_err());
        let err = KeyFileProvider::open(state.path(), true)
            .err()
            .unwrap()
            .to_string();
        assert!(err.contains("open to others"), "{err}");
    }
}
