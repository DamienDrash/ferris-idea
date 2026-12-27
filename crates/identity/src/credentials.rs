//! The systemd credential provider (`SPEC-0385` behaviour 40) for Linux servers without a session
//! bus: KEKs are read from `$CREDENTIALS_DIRECTORY/ferris-idea-identity-kek-<n>`, files of
//! exactly 32 bytes that nobody but the service user and root may read, in a folder nobody else may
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

/// Whether a key with this owner (user, group) and mode has a form in which systemd gives it to the
/// service user `me`. Where the file system keeps access lists, systemd leaves the file to root and
/// names the service user in its list, which shows as the group's `r`; elsewhere it gives the file away.
/// The mode does not say whom else a list names; [`others`] does (`SPEC-0385` v16 behaviour 40).
fn guarded(owner: (u32, u32), mode: u32, me: u32) -> Result<(), &'static str> {
    match (owner, mode) {
        ((0, 0), 0o400 | 0o440) => Ok(()),
        ((user, _), 0o400 | 0o600) if user == me => Ok(()),
        ((user, _), _) if user == me => Err("must have mode 0400 or 0600"),
        ((0, 0), _) => Err("must have mode 0440 or 0400 when it is root's"),
        _ => Err("is not owned by the service user or root"),
    }
}

/// The access list of the open `file`, as the kernel keeps it; `None` without one, also where the file system
/// has none.
#[cfg(target_os = "linux")]
fn access_list(file: &fs::File) -> std::io::Result<Option<Vec<u8>>> {
    use rustix::io::Errno;
    // The kernel's own limit of one attribute, so a list never comes cut off.
    let mut list = vec![0; 1 << 16];
    match rustix::fs::fgetxattr(file, "system.posix_acl_access", &mut list) {
        Ok(len) => {
            list.truncate(len);
            Ok(Some(list))
        }
        Err(Errno::NODATA | Errno::OPNOTSUPP) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// systemd, and so its credentials, exist on Linux only.
#[cfg(not(target_os = "linux"))]
fn access_list(_: &fs::File) -> std::io::Result<Option<Vec<u8>>> {
    Ok(None)
}

/// Whom an access list lets read or write besides its owner, root and the service user `me`, each as `setfacl`
/// names them. An error when the list is not in the form of version 2, the only one there is (acl(5)).
fn others(list: &[u8], me: u32) -> Result<Vec<String>, &'static str> {
    const UNKNOWN: &str = "has an access list in a form that is not known";
    let entries = list.strip_prefix(&2u32.to_le_bytes()).ok_or(UNKNOWN)?;
    let (entries, []) = entries.as_chunks::<8>() else {
        return Err(UNKNOWN);
    };
    let entries = entries.iter().map(|e| {
        let short = |at: usize| u16::from_le_bytes([e[at], e[at + 1]]);
        let id = u32::from_le_bytes([e[4], e[5], e[6], e[7]]);
        (short(0), short(2), id)
    });
    // The mask limits everybody but the owner and the rest of the world.
    let mask = entries.clone().find(|(tag, ..)| *tag == 0x10);
    let mask = mask.map_or(0o7, |(_, rights, _)| rights);
    let mut named = Vec::new();
    for (tag, rights, id) in entries {
        let (rights, who) = match tag {
            0x01 | 0x10 => continue,
            0x02 if id == 0 || id == me => continue,
            0x02 => (rights & mask, format!("u:{id}")),
            0x04 => (rights & mask, "g:".to_owned()),
            0x08 => (rights & mask, format!("g:{id}")),
            0x20 => (rights, "o:".to_owned()),
            _ => return Err(UNKNOWN),
        };
        if rights & 0o6 != 0 {
            named.push(who);
        }
    }
    Ok(named)
}

/// Refuses the open key `file` at `name` when its access list lets somebody else at it.
fn read_by_nobody_else(file: &fs::File, name: &str, me: u32) -> Result<(), IdentityError> {
    let list = access_list(file).map_err(|e| refuse(format!("{name}: its access list: {e}")))?;
    let Some(list) = list else { return Ok(()) };
    let named = others(&list, me).map_err(|why| refuse(format!("{name} {why}")))?;
    if named.is_empty() {
        return Ok(());
    }
    Err(refuse(format!(
        "{name} can be read or changed by others: its access list names {} (`getfacl` shows who that is). \
         systemd writes this list new at each start of the unit, so restart the unit; when they are \
         named again, something on this system adds them after systemd, and that has to end. Whoever \
         was named may have read the key: replace it",
        named.join(", ")
    )))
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
        let name = path.display();
        // Opened once and then checked, so that what is checked is what is read. A pipe is not waited for.
        let opened = fs::OpenOptions::new()
            .read(true)
            .custom_flags(nix::libc::O_NOFOLLOW | nix::libc::O_NONBLOCK)
            .open(&path);
        let mut file = match opened {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) if e.raw_os_error() == Some(nix::libc::ELOOP) => {
                return Err(refuse(format!("{name} is not a plain file")));
            }
            Err(e) => return Err(refuse(format!("{name}: {e}"))),
        };
        let meta = file
            .metadata()
            .map_err(|e| refuse(format!("{name}: {e}")))?;
        if !meta.is_file() {
            return Err(refuse(format!("{name} is not a plain file")));
        }
        let me = nix::unistd::geteuid().as_raw();
        guarded((meta.uid(), meta.gid()), meta.mode() & 0o7777, me)
            .map_err(|why| refuse(format!("{name} {why}")))?;
        read_by_nobody_else(&file, &name.to_string(), me)?;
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

    /// AK-22: systemd's two forms of a credential are taken, and nothing a third could read or change.
    #[test]
    fn a_key_is_readable_for_the_service_user_and_root_only() {
        for (owner, mode) in [
            ((997, 988), 0o400),
            ((997, 988), 0o600),
            ((0, 0), 0o440),
            ((0, 0), 0o400),
        ] {
            assert_eq!(guarded(owner, mode, 997), Ok(()), "{owner:?} {mode:o}");
        }
        for (owner, mode) in [
            ((997, 988), 0o440),
            ((997, 988), 0o404),
            ((0, 0), 0o444),
            ((0, 0), 0o460),
            ((0, 0), 0o640),
            ((0, 0), 0o4440),
            ((0, 988), 0o440),
            ((998, 988), 0o400),
        ] {
            assert!(guarded(owner, mode, 997).is_err(), "{owner:?} {mode:o}");
        }
    }

    /// An access list as the kernel gives it: each entry a tag, rights and an id.
    fn list_of(entries: &[(u16, u16, u32)]) -> Vec<u8> {
        let mut list = 2u32.to_le_bytes().to_vec();
        for (tag, rights, id) in entries {
            list.extend(tag.to_le_bytes());
            list.extend(rights.to_le_bytes());
            list.extend(id.to_le_bytes());
        }
        list
    }

    const NOBODY: u32 = u32::MAX;
    /// What systemd writes for the service user 997.
    const SYSTEMD: [(u16, u16, u32); 5] = [
        (0x01, 4, NOBODY),
        (0x02, 4, 997),
        (0x04, 0, NOBODY),
        (0x10, 4, NOBODY),
        (0x20, 0, NOBODY),
    ];

    /// AK-22 (v16): whoever an access list lets at the key besides the service user and root is named.
    #[test]
    fn an_access_list_names_who_else_gets_at_the_key() {
        let who = |list: &[(u16, u16, u32)]| others(&list_of(list), 997).unwrap();
        assert_eq!(who(&SYSTEMD), Vec::<String>::new());
        assert_eq!(others(&list_of(&SYSTEMD), 998).unwrap(), ["u:997"]);
        let with = |at: usize, entry| {
            let mut list = SYSTEMD.to_vec();
            list.insert(at, entry);
            who(&list)
        };
        assert_eq!(with(2, (0x02, 4, 1000)), ["u:1000"]);
        assert_eq!(with(3, (0x08, 4, 27)), ["g:27"]);
        // The mask leaves no more than reading.
        assert_eq!(with(2, (0x02, 2, 1000)), Vec::<String>::new());
        assert_eq!(with(2, (0x02, 7, 0)), Vec::<String>::new());
        let mut list = SYSTEMD;
        list[2].1 = 4;
        assert_eq!(who(&list), ["g:"]);
        list[3].1 = 0;
        assert_eq!(who(&list), Vec::<String>::new());
        list[4].1 = 4;
        assert_eq!(who(&list), ["o:"]);
        // Writing alone counts, also without a mask.
        assert_eq!(who(&[(0x01, 6, NOBODY), (0x08, 2, 27)]), ["g:27"]);

        let whole = list_of(&SYSTEMD);
        let mut other = whole.clone();
        other[0] = 3;
        for list in [&whole[..whole.len() - 1], &whole[..2], &other] {
            assert!(others(list, 997).is_err(), "{list:?}");
        }
        assert!(others(&list_of(&[(0x40, 4, 1000)]), 997).is_err());
    }

    /// AK-22 (v16): the list is read from the open file, and a file system without lists has none.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_access_list_of_the_open_file_is_read() {
        use rustix::io::Errno;
        let d = dir_with(&[(1, 32, 0o600)]);
        let file = fs::File::open(d.path().join(format!("{PREFIX}1"))).unwrap();
        assert!(access_list(&file).unwrap().is_none());
        assert!(read_by_nobody_else(&file, "the key", 997).is_ok());

        let mut list = SYSTEMD.to_vec();
        list.insert(2, (0x02, 4, 54321));
        let name = "system.posix_acl_access";
        let flags = rustix::fs::XattrFlags::empty();
        match rustix::fs::fsetxattr(&file, name, &list_of(&list), flags) {
            Err(Errno::OPNOTSUPP) => {
                assert!(access_list(&file).unwrap().is_none());
                eprintln!("this file system keeps no access lists");
                return;
            }
            set => set.unwrap(),
        }
        let e = read_by_nobody_else(&file, "the key", 997).unwrap_err();
        assert!(e.to_string().contains("names u:54321 ("), "{e}");
        let file = fs::File::open("/proc/self/status").unwrap();
        assert!(access_list(&file).unwrap().is_none());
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
        let keys = KeyRing::new(Arc::new(p));
        let err = keys.kek(2).unwrap_err();
        assert!(err.to_string().contains("not a plain file"), "{err}");
        // A pipe that nobody writes to is refused, not waited for.
        let pipe = d.path().join(format!("{PREFIX}3"));
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        let err = keys.kek(3).unwrap_err();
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
