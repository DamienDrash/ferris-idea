//! The reattach socket of a stdio backend (`ADR-0025` §5, SEC-11): one Unix domain socket per
//! session in a folder of mode 0700 owned by the user; a peer with another user id is refused
//! before a byte is read; the first message must be `session.resume` with the token.

use std::path::{Path, PathBuf};

use ferris_idea_core::private_fs;

/// Why a private folder or a peer was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PrivateError {
    /// The folder belongs to another user.
    #[error("{0} belongs to user {1}, not to this user ({2}); refusing to use it")]
    Owner(PathBuf, u32, u32),
    /// The folder could not be made private.
    #[error("{0}: {1}")]
    Io(PathBuf, String),
    /// The peer of a socket is another user.
    #[error("peer user {0} is not this user ({1}); refused before reading")]
    Peer(u32, u32),
}

/// Refuses a peer whose user id is not ours.
pub fn check_peer(peer_uid: u32, own_uid: u32) -> Result<(), PrivateError> {
    if peer_uid == own_uid {
        Ok(())
    } else {
        Err(PrivateError::Peer(peer_uid, own_uid))
    }
}

/// The user id of this process.
#[cfg(unix)]
pub fn own_uid() -> u32 {
    nix::unistd::getuid().as_raw()
}

/// Creates `dir` (and parents) as needed and makes sure it is ours with mode 0700: a folder of
/// another user is refused, our own one with wider rights is narrowed.
#[cfg(unix)]
pub fn private_dir(dir: &Path) -> Result<PathBuf, PrivateError> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let io = |e: std::io::Error| PrivateError::Io(dir.to_path_buf(), e.to_string());
    std::fs::create_dir_all(dir).map_err(io)?;
    let meta = std::fs::symlink_metadata(dir).map_err(io)?;
    if !meta.is_dir() {
        return Err(PrivateError::Io(dir.to_path_buf(), "not a folder".into()));
    }
    if meta.uid() != own_uid() {
        return Err(PrivateError::Owner(
            dir.to_path_buf(),
            meta.uid(),
            own_uid(),
        ));
    }
    if meta.mode() & 0o777 != 0o700 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(io)?;
    }
    Ok(dir.to_path_buf())
}

/// The same off Unix (`SPEC-0321` v16 behaviour 8a): on Windows a protected access control list
/// with the current user as its only entry, checked after it was made; a folder of another user, a
/// link and a junction are refused. Where a system has neither, it is refused.
#[cfg(not(unix))]
pub fn private_dir(dir: &Path) -> Result<PathBuf, PrivateError> {
    private_fs::create_dir_all(dir)
        .map(|()| dir.to_path_buf())
        .map_err(|e| PrivateError::Io(dir.to_path_buf(), e.to_string()))
}

/// Opens the lock file `path`, private (0600; the current user only on Windows), made when missing;
/// it is locked until the answered file is dropped.
pub fn lock_private(path: &Path) -> std::io::Result<std::fs::File> {
    // Windows refuses a lock through a file opened only for appending.
    let mut options = std::fs::OpenOptions::new();
    options.read(cfg!(windows)).append(true).create(true);
    let f = private_fs::open(path, &mut options)?;
    f.lock()?;
    Ok(f)
}

/// Writes `bytes` to `path`, private as [`lock_private`], through a temporary file, private from
/// its creation, and a rename over what is there (`SPEC-0262`).
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".tmp-{}", std::process::id()));
    let tmp = path.with_file_name(name);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    let result = private_fs::open(&tmp, &mut options)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Appends one line to `path`, creating it private as [`lock_private`].
pub fn append_private(path: &Path, line: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    let mut f = private_fs::open(path, options.append(true).create(true))?;
    f.write_all(line.as_bytes())?;
    f.write_all(b"\n")
}

/// The default folder of reattach sockets: `$XDG_RUNTIME_DIR/ferris-idea`, else
/// `~/.cache/ferris-idea/run`.
pub fn default_run_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d).join("ferris-idea"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache/ferris-idea/run"))
}

/// The socket of session `id` in `dir`.
pub fn socket_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.sock"))
}

/// The peer user id of a connected socket.
#[cfg(unix)]
pub fn peer_uid(stream: &std::os::unix::net::UnixStream) -> std::io::Result<u32> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let cred = nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::PeerCredentials)
            .map_err(std::io::Error::from)?;
        Ok(cred.uid())
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        let (uid, _) = nix::unistd::getpeereid(stream).map_err(std::io::Error::from)?;
        Ok(uid.as_raw())
    }
}

/// The id that names the listener of a workspace's backend instead of a waiting session: each
/// connection to it is a new session (`SPEC-0386` behaviour 58).
pub const WORKSPACE: &str = "workspace";

/// Connects standard input and output to the socket of session `id` (`ferris-idea serve --attach`)
/// or to [`WORKSPACE`]; returns when either side ends, and then the process ends. Nothing but the bytes passes; the token travels inside.
#[cfg(unix)]
pub fn bridge_stdio(dir: &Path, id: &str) -> std::io::Result<()> {
    use std::io::{Read, Write};
    let known = id == WORKSPACE || (!id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit()));
    if !known {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a session id",
        ));
    }
    fn copy(from: &mut impl Read, to: &mut impl Write) {
        let mut buf = [0u8; 64 << 10];
        while let Ok(n @ 1..) = from.read(&mut buf) {
            if to.write_all(&buf[..n]).and_then(|()| to.flush()).is_err() {
                break;
            }
        }
    }
    let mut from_socket = std::os::unix::net::UnixStream::connect(socket_path(dir, id))?;
    let mut to_socket = from_socket.try_clone()?;
    // Standard input cannot be interrupted, so it has the thread that is left behind when the
    // socket ends first; when it ends itself, the socket is closed and the loop below ends.
    std::thread::spawn(move || {
        copy(&mut std::io::stdin().lock(), &mut to_socket);
        let _ = to_socket.shutdown(std::net::Shutdown::Both);
    });
    copy(&mut from_socket, &mut std::io::stdout().lock());
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    #[test]
    fn peers_of_other_users_and_open_folders_are_refused() {
        assert!(check_peer(501, 501).is_ok());
        let e = check_peer(0, 501).unwrap_err();
        assert!(e.to_string().contains("refused before reading"), "{e}");

        let dir = std::env::temp_dir().join(format!("ferris-idea-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        private_dir(&dir).unwrap();
        assert_eq!(std::fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
        let file = dir.join("state.json");
        write_private(&file, b"{}").unwrap();
        append_private(&dir.join("audit.jsonl"), "{}").unwrap();
        for f in [&file, &dir.join("audit.jsonl")] {
            assert_eq!(std::fs::metadata(f).unwrap().mode() & 0o777, 0o600);
        }
        // A folder of another user (the root folder is root's) is refused.
        if own_uid() != 0 {
            assert!(matches!(
                private_dir(Path::new("/")),
                Err(PrivateError::Owner(..))
            ));
        }
        // A real socket reports our own user id as its peer.
        let sock = socket_path(&dir, "abc");
        let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
        let client = std::os::unix::net::UnixStream::connect(&sock).unwrap();
        let (server, _) = listener.accept().unwrap();
        assert_eq!(peer_uid(&server).unwrap(), own_uid());
        assert_eq!(peer_uid(&client).unwrap(), own_uid());
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// What every system with private files keeps (`SPEC-0321` v16 AK-40); on Windows the owner and the
/// access control list are read back.
#[cfg(all(test, any(unix, windows)))]
mod private_tests {
    use super::*;

    #[test]
    fn files_and_folders_are_private_replaced_and_locked() {
        let base = std::env::temp_dir().join(format!("ferris-idea-private-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        // A folder that is there with wider rights is narrowed, a missing one is made private.
        std::fs::create_dir_all(&base).unwrap();
        for dir in [base.clone(), base.join("remote").join("local")] {
            assert_eq!(private_dir(&dir).unwrap(), dir);
            assert!(private_fs::is_owner_only(&dir).unwrap());
        }
        let state = base.join("state.json");
        // A file that was there with the folder's rights is replaced by a private one.
        std::fs::write(&state, "old and longer").unwrap();
        for text in ["first", "2"] {
            write_private(&state, text.as_bytes()).unwrap();
            assert_eq!(std::fs::read_to_string(&state).unwrap(), text);
            assert!(private_fs::is_owner_only(&state).unwrap());
        }
        let log = base.join("audit.jsonl");
        append_private(&log, "a").unwrap();
        append_private(&log, "b").unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "a\nb\n");
        assert!(private_fs::is_owner_only(&log).unwrap());
        assert_eq!(
            std::fs::read_dir(&base).unwrap().count(),
            3,
            "no temporary file is left"
        );

        let lock = base.join("room.lock");
        let held = lock_private(&lock).unwrap();
        assert!(private_fs::is_owner_only(&lock).unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        let second = lock.clone();
        let waiting = std::thread::spawn(move || {
            let f = lock_private(&second);
            tx.send(()).unwrap();
            f.map(drop)
        });
        let soon = std::time::Duration::from_millis(200);
        assert!(rx.recv_timeout(soon).is_err(), "the second waits");
        drop(held);
        waiting.join().unwrap().unwrap();

        // A file is no folder.
        assert!(private_dir(&log).is_err());
        let _ = std::fs::remove_dir_all(base);
    }
}
