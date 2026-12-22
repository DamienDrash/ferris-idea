//! The export reads the data folder while programs of a project may replace a file or folder with a
//! link: every file and folder is opened beneath the data folder without following any link on the
//! way (SPEC-0317 behaviour 18b).

use std::{ffi::OsString, fs::File, io, path::Path};

/// What a name in a folder is.
pub enum Found {
    /// A regular file.
    File,
    /// A folder.
    Dir,
    /// A link with its target.
    Link(OsString),
    /// A pipe, a socket or a device.
    Special,
}

#[cfg(unix)]
mod sys {
    use nix::{
        dir::Dir,
        fcntl::{AtFlags, OFlag, open, openat, readlinkat},
        sys::stat::{Mode, SFlag, fstatat},
    };
    use std::os::{fd::OwnedFd, unix::ffi::OsStrExt as _};

    use super::*;

    /// `rel` beneath `root`, which may itself be reached through a link.
    fn reach(root: &Path, rel: &Path, last: OFlag) -> io::Result<OwnedFd> {
        let way = OFlag::O_RDONLY | OFlag::O_CLOEXEC;
        let root = open(root, way | OFlag::O_DIRECTORY, Mode::empty())?;
        let last = way | last | OFlag::O_NOFOLLOW;
        #[cfg(target_os = "linux")]
        {
            use nix::{
                errno::Errno,
                fcntl::{OpenHow, ResolveFlag, openat2},
            };
            let beneath = ResolveFlag::RESOLVE_BENEATH
                | ResolveFlag::RESOLVE_NO_MAGICLINKS
                | ResolveFlag::RESOLVE_NO_SYMLINKS;
            let rel = if rel.as_os_str().is_empty() {
                Path::new(".")
            } else {
                rel
            };
            match openat2(&root, rel, OpenHow::new().flags(last).resolve(beneath)) {
                // An old kernel or a filter without the call: folder by folder, as strict.
                Err(Errno::ENOSYS | Errno::EPERM | Errno::EAGAIN) => {}
                other => return Ok(other?),
            }
        }
        let mut at = root;
        let mut parts = rel.iter().peekable();
        while let Some(part) = parts.next() {
            let flags = match parts.peek() {
                Some(_) => way | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW,
                None => last,
            };
            at = openat(&at, part, flags, Mode::empty())?;
        }
        Ok(at)
    }

    /// The names in the folder `rel` with what they are.
    pub fn list(root: &Path, rel: &Path) -> io::Result<Vec<(OsString, Found)>> {
        let mut dir = Dir::from_fd(reach(root, rel, OFlag::O_DIRECTORY)?)?;
        let entries = dir.iter().collect::<nix::Result<Vec<_>>>()?;
        let mut found = Vec::new();
        for entry in entries {
            let name = entry.file_name();
            if matches!(name.to_bytes(), b"." | b"..") {
                continue;
            }
            let mode = fstatat(&dir, name, AtFlags::AT_SYMLINK_NOFOLLOW)?.st_mode;
            let kind = match SFlag::from_bits_truncate(mode & SFlag::S_IFMT.bits()) {
                SFlag::S_IFREG => Found::File,
                SFlag::S_IFDIR => Found::Dir,
                SFlag::S_IFLNK => Found::Link(readlinkat(&dir, name)?),
                _ => Found::Special,
            };
            let name = std::ffi::OsStr::from_bytes(name.to_bytes()).to_owned();
            found.push((name, kind));
        }
        Ok(found)
    }

    /// The regular file `rel`; anything else is refused without waiting for it.
    pub fn file(root: &Path, rel: &Path) -> io::Result<File> {
        let file = File::from(reach(root, rel, OFlag::O_NONBLOCK | OFlag::O_NOCTTY)?);
        if !file.metadata()?.is_file() {
            return Err(io::Error::other(format!(
                "{} is no regular file any more; export again",
                rel.display()
            )));
        }
        Ok(file)
    }
}

/// The export needs a Unix host; elsewhere it reads nothing.
#[cfg(not(unix))]
mod sys {
    use super::*;

    pub fn list(_: &Path, _: &Path) -> io::Result<Vec<(OsString, Found)>> {
        Err(io::Error::other("the export needs a Unix host"))
    }

    pub fn file(_: &Path, _: &Path) -> io::Result<File> {
        Err(io::Error::other("the export needs a Unix host"))
    }
}

pub use sys::{file, list};
