//! The private local channel to the programs of one Git command (`SPEC-0353` behaviours 12c, 12f
//! and 12h): a Unix socket in a new folder with mode 0700, or on Windows a named pipe that only the
//! current user can open. There is no third way: where neither can be made, the use fails.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::VaultError;

/// Whether the channel of Windows has passed the tests of `SPEC-0353` AK-17 on a real Windows: they ran
/// on Windows 11 on 2026-12-25 at 1766b823d (36 of the vault, 15 of `win-acl`, none failed). With
/// `false` Git, SSH and KeePassXC refuse a vault value there (behaviours 12g and 12h).
const RUN_ON_WINDOWS: bool = true;

/// Whether this system offers the channel.
pub(crate) const OFFERED: bool = cfg!(unix) || (cfg!(windows) && RUN_ON_WINDOWS);

pub(crate) use os::{Family, Listener, Stream, connect};

/// Refuses to start a session where the channel is not offered, whoever asks. Only the crate's own
/// tests pass, which are the ones to run on Windows first.
pub(crate) fn check_offered() -> Result<(), VaultError> {
    if OFFERED || cfg!(test) {
        return Ok(());
    }
    Err(VaultError::Refused(crate::git_auth::NO_CHANNEL.into()))
}

/// `bytes` random bytes as hexadecimal digits.
pub(crate) fn random_hex(bytes: usize) -> Result<String, VaultError> {
    let mut buf = zeroize::Zeroizing::new(vec![0u8; bytes]);
    getrandom::fill(&mut buf).map_err(|e| VaultError::Io(format!("no random source: {e}")))?;
    Ok(data_encoding::HEXLOWER.encode(&buf))
}

/// A new folder in the temporary folder that only the current user can enter.
pub(crate) fn private_dir(tag: &str) -> Result<PathBuf, VaultError> {
    let dir = std::env::temp_dir().join(format!("ferris-idea-{tag}-{}", random_hex(8)?));
    os::make_private(&dir).map_err(|e| VaultError::Io(e.to_string()))?;
    Ok(dir)
}

/// Hands every connection to `each` until `stop` is set; [`wake`] makes it look.
pub(crate) fn serve(mut listener: Listener, stop: &AtomicBool, each: impl Fn(Stream)) {
    loop {
        let next = listener.accept();
        if stop.load(Ordering::SeqCst) {
            return;
        }
        match next {
            Ok(stream) => each(stream),
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// Sets `stop` and wakes the listener at `address`, so it sees it.
pub(crate) fn wake(stop: &AtomicBool, address: &OsStr) {
    stop.store(true, Ordering::SeqCst);
    let _ = connect(address);
}

#[cfg(unix)]
mod os {
    use std::io;
    use std::os::unix::fs::DirBuilderExt;
    use std::os::unix::net::UnixListener;

    use super::*;

    pub(crate) use std::os::unix::net::UnixStream as Stream;

    pub(crate) struct Listener(UnixListener);

    /// The Git command and what it starts. Not told apart here: the socket's folder keeps other
    /// users out, and a program of the same user is the limit ADR-0033 V4 names.
    pub(crate) struct Family;

    impl Family {
        pub(crate) fn new() -> io::Result<Self> {
            Ok(Self)
        }

        pub(crate) fn admit(&self, _id: u32) -> io::Result<()> {
            Ok(())
        }

        pub(crate) fn has(&self, _client: &Stream) -> bool {
            true
        }
    }

    impl Listener {
        /// Listens on a socket in the private folder `dir`; returns its address too.
        pub(crate) fn bind(dir: &Path) -> io::Result<(Self, OsString)> {
            let socket = dir.join("s");
            Ok((Self(UnixListener::bind(&socket)?), socket.into()))
        }

        pub(super) fn accept(&mut self) -> io::Result<Stream> {
            self.0.accept().map(|(stream, _)| stream)
        }
    }

    pub(crate) fn connect(address: &OsStr) -> io::Result<Stream> {
        Stream::connect(address)
    }

    pub(super) fn make_private(dir: &Path) -> io::Result<()> {
        std::fs::DirBuilder::new().mode(0o700).create(dir)
    }
}

#[cfg(windows)]
mod os {
    use std::io;

    use super::*;

    pub(crate) use ferris_idea_win_acl::PipeStream as Stream;

    pub(crate) struct Listener(ferris_idea_win_acl::PipeListener);

    /// The Git command and what it starts; nobody belongs to it before [`Family::admit`].
    pub(crate) struct Family(ferris_idea_win_acl::Family);

    impl Family {
        pub(crate) fn new() -> io::Result<Self> {
            ferris_idea_win_acl::Family::new().map(Self)
        }

        pub(crate) fn admit(&self, id: u32) -> io::Result<()> {
            self.0.admit(id)
        }

        /// Whether the program at the other end belongs to it; not when that cannot be told.
        pub(crate) fn has(&self, client: &Stream) -> bool {
            client.client_is_of(&self.0).unwrap_or(false)
        }
    }

    impl Listener {
        /// Listens on a pipe with a random name; its address is the bare name, so nothing that
        /// reads it can be led to another machine. The folder holds no socket on Windows.
        pub(crate) fn bind(_dir: &Path) -> io::Result<(Self, OsString)> {
            let random = random_hex(16).map_err(|e| io::Error::other(e.to_string()))?;
            let name = format!("ferris-idea-{random}");
            Ok((
                Self(ferris_idea_win_acl::PipeListener::bind(&name)?),
                name.into(),
            ))
        }

        pub(super) fn accept(&mut self) -> io::Result<Stream> {
            self.0.accept(Duration::from_secs(1))
        }
    }

    /// Connects to the pipe of the bare name `address`; one with a separator is refused.
    pub(crate) fn connect(address: &OsStr) -> io::Result<Stream> {
        let name = address
            .to_str()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        ferris_idea_win_acl::connect(name)
    }

    pub(super) fn make_private(dir: &Path) -> io::Result<()> {
        ferris_idea_win_acl::create_private_dir(dir)
    }
}
