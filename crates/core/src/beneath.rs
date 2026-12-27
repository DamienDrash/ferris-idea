//! Files of a project, reached beneath its opened folder (`SPEC-0317` behaviour 18b): the caller
//! looks the name up once, links inside the project included; then the kernel opens the file's
//! folder without following any link, and everything happens in that open folder. A link that another
//! program puts in the way in between makes the call fail; it never leads out of the project.

use std::ffi::{OsStr, OsString};
use std::io::{Error, ErrorKind, Read as _, Result, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

/// Folders within folders a deletion goes down, so a hostile tree cannot use up the stack.
#[cfg(unix)]
const MAX_DEPTH: usize = 512;

/// What a name is on disk, links not followed.
pub struct Meta {
    /// `file`, `dir` or `link`.
    pub kind: &'static str,
    /// A file with contents, not a pipe, socket or device.
    pub regular: bool,
    /// Size in bytes.
    pub len: u64,
    /// Time of the last change.
    pub modified: Option<SystemTime>,
    /// The file's number on its disk, where the system has one.
    pub inode: Option<u64>,
    /// Mode or attributes.
    pub permissions: std::fs::Permissions,
}

/// What an entry of a listed folder is; links, pipes, sockets and devices are neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A folder.
    Folder,
    /// A regular file.
    File,
    /// Anything else, which a walk leaves out.
    Other,
}

/// A folder of the project held open, for a walk downwards: what lies in it is reached from the open
/// folder, so nothing that is put in its way or in the way of a folder above leads out of the project.
pub struct Folder(sys::Folder);

impl Folder {
    /// The project folder itself.
    pub fn root(root: &Path) -> Result<Self> {
        sys::root(root).map(Self)
    }

    /// The folder `rel` below this one (this one when empty), no part of it a link.
    pub fn below(&self, rel: &Path) -> Result<Self> {
        sys::folder(&self.0, rel).map(Self)
    }

    /// What lies in it, in no order; what goes meanwhile is left out.
    pub fn entries(&self) -> Result<Vec<(OsString, Kind)>> {
        sys::kinds(&self.0)
    }

    /// The contents of the regular file `name` in it, at most `max` bytes.
    pub fn read(&self, name: &OsStr, max: u64) -> Result<Vec<u8>> {
        limited(regular(sys::open(&self.0, name)?)?, max)
    }
}

/// A name in a folder of the project that is held open.
pub struct Entry {
    dir: sys::Folder,
    name: OsString,
    /// The path from the project folder with links resolved; empty for that folder itself.
    pub place: PathBuf,
}

impl Entry {
    /// `place` (relative, no part of it a link), with `make` also making the missing folders.
    pub fn inside(root: &Path, place: &Path, make: bool) -> Result<Self> {
        let parent = place.parent().unwrap_or(Path::new(""));
        let base = sys::root(root)?;
        let dir = match sys::folder(&base, parent) {
            Err(e) if make && e.kind() == ErrorKind::NotFound => make_folders(base, parent),
            other => other,
        }?;
        Ok(Self {
            dir,
            name: place.file_name().unwrap_or(OsStr::new(".")).to_owned(),
            place: place.to_owned(),
        })
    }

    /// Whether this is the project folder itself.
    pub fn is_root(&self) -> bool {
        self.place.as_os_str().is_empty()
    }

    /// What the name is, a link not followed.
    pub fn stat(&self) -> Result<Meta> {
        sys::stat(&self.dir, &self.name)
    }

    /// Whether anything has this name, a link that leads nowhere included.
    pub fn exists(&self) -> bool {
        self.stat().is_ok()
    }

    /// The names in this folder with what they are; one that goes meanwhile is left out.
    pub fn list(&self) -> Result<Vec<(OsString, Meta)>> {
        let dir = sys::folder(&self.dir, Path::new(&self.name))?;
        Ok(sys::names(&dir)?
            .into_iter()
            .filter_map(|n| sys::stat(&dir, &n).ok().map(|m| (n, m)))
            .collect())
    }

    /// Every regular file below, or this file itself, in no order: links and pipes are left out,
    /// and folders whose name `skip` says.
    pub fn files(&self, skip: &dyn Fn(&OsStr) -> bool) -> Result<Vec<(PathBuf, Meta)>> {
        let meta = self.stat()?;
        if meta.kind != "dir" {
            let own = meta.regular.then(|| (self.place.clone(), meta));
            return Ok(own.into_iter().collect());
        }
        let top = sys::folder(&self.dir, Path::new(&self.name))?;
        let (mut found, mut pending) = (Vec::new(), vec![PathBuf::new()]);
        while let Some(rel) = pending.pop() {
            let dir = sys::folder(&top, &rel)?;
            for name in sys::names(&dir)? {
                match sys::stat(&dir, &name) {
                    Ok(m) if m.kind == "dir" && !skip(&name) => pending.push(rel.join(name)),
                    Ok(m) if m.regular => found.push((self.place.join(&rel).join(name), m)),
                    _ => {}
                }
            }
        }
        Ok(found)
    }

    /// The file for reading; what is no regular file is refused without waiting for it.
    pub fn open(&self) -> Result<std::fs::File> {
        regular(sys::open(&self.dir, &self.name)?)
    }

    /// The contents, as [`Entry::open`], of a file of at most `max` bytes: a program can make a file of any
    /// size that takes no room on the disk, and one that grows meanwhile is not read further.
    pub fn read(&self, max: u64) -> Result<(std::fs::Metadata, Vec<u8>)> {
        let file = self.open()?;
        let meta = file.metadata()?;
        Ok((meta, limited(file, max)?))
    }

    /// Writes `bytes` through a new file renamed into place, keeping the mode.
    pub fn replace(&self, bytes: &[u8]) -> Result<()> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let old = self.stat().ok().filter(|m| m.kind != "link");
        if old.as_ref().is_some_and(|m| !m.regular) {
            return Err(not_regular());
        }
        let (pid, n) = (std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let mut tmp = self.name.clone();
        tmp.push(format!(".ferris-idea-write-{pid}-{n}"));
        let mut file = sys::create(&self.dir, &tmp)?;
        let written = file.write_all(bytes).and_then(|()| match old {
            Some(m) => file.set_permissions(m.permissions),
            None => Ok(()),
        });
        drop(file);
        let done = written.and_then(|()| sys::rename(&self.dir, &tmp, &self.dir, &self.name));
        if done.is_err() {
            let _ = sys::remove_file(&self.dir, &tmp);
        }
        done
    }

    /// Adds `bytes` at the end, making the file when it is missing.
    pub fn append(&self, bytes: &[u8]) -> Result<()> {
        regular(sys::append(&self.dir, &self.name)?)?.write_all(bytes)
    }

    /// A new file; an existing name is an error.
    pub fn create(&self, bytes: &[u8]) -> Result<()> {
        sys::create(&self.dir, &self.name)?.write_all(bytes)
    }

    /// A new folder; an existing name is an error.
    pub fn create_folder(&self) -> Result<()> {
        sys::make_folder(&self.dir, &self.name)
    }

    /// Gives it the name `to`, replacing what a rename replaces.
    pub fn rename(&self, to: &Self) -> Result<()> {
        sys::rename(&self.dir, &self.name, &to.dir, &to.name)
    }

    /// Deletes the file, the link or the folder with everything in it.
    pub fn remove(&self) -> Result<()> {
        if self.stat()?.kind == "dir" {
            sys::remove_tree(&self.dir, &self.name)
        } else {
            sys::remove_file(&self.dir, &self.name)
        }
    }
}

fn regular(file: std::fs::File) -> Result<std::fs::File> {
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        Err(not_regular())
    }
}

/// The contents of `file` when they are at most `max` bytes, else [`ErrorKind::FileTooLarge`].
fn limited(file: std::fs::File, max: u64) -> Result<Vec<u8>> {
    let too_large = || {
        let text = format!("larger than {} MiB", max >> 20);
        Error::new(ErrorKind::FileTooLarge, text)
    };
    if file.metadata()?.len() > max {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    file.take(max.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(too_large());
    }
    Ok(bytes)
}

/// Whether `e` says that a folder or file listed before is not there any more, or that something else has
/// its name now, a link included.
pub fn is_gone(e: &Error) -> bool {
    #[cfg(unix)]
    if e.raw_os_error() == Some(nix::errno::Errno::ELOOP as i32) {
        return true;
    }
    matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// The contents of the file `relative` of the project at `root`, at most `max` bytes. A link
/// inside the project is looked up once, and what it names is opened as any other place.
pub fn read_file(root: &Path, relative: &Path, max: u64) -> Result<(std::fs::Metadata, Vec<u8>)> {
    let read = |place: &Path| Entry::inside(root, place, false)?.read(max);
    match read(relative) {
        Err(e)
            if !matches!(
                e.kind(),
                ErrorKind::NotFound
                    | ErrorKind::PermissionDenied
                    | ErrorKind::FileTooLarge
                    | ErrorKind::InvalidInput
            ) =>
        {
            let real = root.join(relative).canonicalize()?;
            let place = real
                .strip_prefix(root.canonicalize()?)
                .map_err(|_| Error::new(ErrorKind::InvalidInput, "outside the project"))?;
            read(place)
        }
        other => other,
    }
}

/// The contents of the regular file at `path`, for a file that lies outside the project or that a link
/// may stand for: nothing here waits for a pipe, and at most `max` bytes are read.
pub fn read_regular(path: &Path, max: u64) -> Result<Vec<u8>> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.custom_flags(nix::libc::O_NONBLOCK | nix::libc::O_NOCTTY);
    }
    limited(regular(options.open(path)?)?, max)
}

fn not_regular() -> Error {
    Error::new(ErrorKind::InvalidInput, "not a regular file")
}

fn make_folders(mut dir: sys::Folder, rel: &Path) -> Result<sys::Folder> {
    for part in rel {
        dir = match sys::folder(&dir, Path::new(part)) {
            Err(e) if e.kind() == ErrorKind::NotFound => match sys::make_folder(&dir, part) {
                Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
                _ => sys::folder(&dir, Path::new(part))?,
            },
            other => other?,
        };
    }
    Ok(dir)
}

#[cfg(unix)]
mod sys {
    use std::fs::File;
    use std::os::fd::OwnedFd;
    use std::os::unix::ffi::OsStrExt as _;
    use std::os::unix::fs::PermissionsExt as _;
    use std::time::Duration;

    use nix::fcntl::{AtFlags, OFlag, open as open_path, openat, renameat};
    use nix::sys::stat::{Mode, SFlag, fstatat, mkdirat};
    use nix::unistd::{UnlinkatFlags, unlinkat};

    use super::*;

    pub type Folder = OwnedFd;

    /// How folders on the way are opened: never through a link; on Linux without the right to
    /// list them, which passing through does not need.
    fn way() -> OFlag {
        let flags = OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
        #[cfg(target_os = "linux")]
        let flags = flags | OFlag::O_PATH;
        flags
    }

    pub fn root(path: &Path) -> Result<Folder> {
        Ok(open_path(path, way(), Mode::empty())?)
    }

    /// The folder `rel` beneath `at` (`at` itself when empty), no part of it a link.
    pub fn folder(at: &Folder, rel: &Path) -> Result<Folder> {
        #[cfg(target_os = "linux")]
        {
            use nix::errno::Errno;
            use nix::fcntl::{OpenHow, ResolveFlag, openat2};
            let beneath = ResolveFlag::RESOLVE_BENEATH
                | ResolveFlag::RESOLVE_NO_MAGICLINKS
                | ResolveFlag::RESOLVE_NO_SYMLINKS;
            let rel = if rel.as_os_str().is_empty() {
                Path::new(".")
            } else {
                rel
            };
            match openat2(at, rel, OpenHow::new().flags(way()).resolve(beneath)) {
                // An old kernel or a filter without the call: folder by folder, as strict.
                Err(Errno::ENOSYS | Errno::EPERM | Errno::EAGAIN) => {}
                other => return Ok(other?),
            }
        }
        let mut dir = openat(at, ".", way(), Mode::empty())?;
        for part in rel {
            dir = openat(&dir, part, way(), Mode::empty())?;
        }
        Ok(dir)
    }

    pub fn open(at: &Folder, name: &OsStr) -> Result<File> {
        let flags = OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
        let waitless = OFlag::O_NONBLOCK | OFlag::O_NOCTTY;
        Ok(openat(at, name, flags | waitless, Mode::empty())?.into())
    }

    pub fn create(at: &Folder, name: &OsStr) -> Result<File> {
        let flags = OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL;
        let flags = flags | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
        Ok(openat(at, name, flags, Mode::from_bits_truncate(0o666))?.into())
    }

    pub fn append(at: &Folder, name: &OsStr) -> Result<File> {
        let flags = OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_APPEND;
        let flags = flags | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC | OFlag::O_NONBLOCK;
        Ok(openat(at, name, flags, Mode::from_bits_truncate(0o666))?.into())
    }

    pub fn make_folder(at: &Folder, name: &OsStr) -> Result<()> {
        Ok(mkdirat(at, name, Mode::from_bits_truncate(0o777))?)
    }

    pub fn stat(at: &Folder, name: &OsStr) -> Result<Meta> {
        let s = fstatat(at, name, AtFlags::AT_SYMLINK_NOFOLLOW)?;
        // Sixteen bits on macOS, already `u32` on Linux.
        #[cfg_attr(
            any(target_os = "linux", target_os = "android"),
            expect(clippy::useless_conversion, reason = "another type on macOS")
        )]
        let mode = u32::from(s.st_mode);
        let format = SFlag::from_bits_truncate(s.st_mode & SFlag::S_IFMT.bits());
        Ok(Meta {
            kind: match format {
                SFlag::S_IFLNK => "link",
                SFlag::S_IFDIR => "dir",
                _ => "file",
            },
            regular: format == SFlag::S_IFREG,
            len: u64::try_from(s.st_size).unwrap_or(0),
            modified: u64::try_from(s.st_mtime).ok().and_then(|secs| {
                let nanos = u32::try_from(s.st_mtime_nsec).unwrap_or(0);
                SystemTime::UNIX_EPOCH.checked_add(Duration::new(secs, nanos))
            }),
            inode: Some(s.st_ino),
            permissions: std::fs::Permissions::from_mode(mode & 0o7777),
        })
    }

    fn listed(at: &Folder) -> Result<Vec<(OsString, Option<nix::dir::Type>)>> {
        let flags = OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_CLOEXEC;
        let dir = nix::dir::Dir::from_fd(openat(at, ".", flags, Mode::empty())?)?;
        let mut names = Vec::new();
        for entry in dir {
            let entry = entry?;
            let name = entry.file_name().to_bytes();
            if name != b"." && name != b".." {
                names.push((OsStr::from_bytes(name).to_owned(), entry.file_type()));
            }
        }
        Ok(names)
    }

    pub fn names(at: &Folder) -> Result<Vec<OsString>> {
        Ok(listed(at)?.into_iter().map(|(name, _)| name).collect())
    }

    pub fn kinds(at: &Folder) -> Result<Vec<(OsString, Kind)>> {
        use nix::dir::Type;
        let kind = |name: &OsString, listed| match listed {
            Some(Type::Directory) => Some(Kind::Folder),
            Some(Type::File) => Some(Kind::File),
            Some(_) => Some(Kind::Other),
            // A disk that does not say it in the listing.
            None => stat(at, name).ok().map(|m| match (m.kind, m.regular) {
                ("dir", _) => Kind::Folder,
                (_, true) => Kind::File,
                _ => Kind::Other,
            }),
        };
        let all = listed(at)?.into_iter();
        Ok(all
            .filter_map(|(name, listed)| kind(&name, listed).map(|k| (name, k)))
            .collect())
    }

    pub fn rename(from: &Folder, a: &OsStr, to: &Folder, b: &OsStr) -> Result<()> {
        Ok(renameat(from, a, to, b)?)
    }

    pub fn remove_file(at: &Folder, name: &OsStr) -> Result<()> {
        Ok(unlinkat(at, name, UnlinkatFlags::NoRemoveDir)?)
    }

    pub fn remove_tree(at: &Folder, name: &OsStr) -> Result<()> {
        remove_level(at, name, 0)
    }

    fn remove_level(at: &Folder, name: &OsStr, depth: usize) -> Result<()> {
        if depth > MAX_DEPTH {
            return Err(Error::other("too many folders within folders"));
        }
        let dir = folder(at, Path::new(name))?;
        for child in names(&dir)? {
            let gone = match stat(&dir, &child) {
                Ok(m) if m.kind == "dir" => remove_level(&dir, &child, depth + 1),
                Ok(_) => remove_file(&dir, &child),
                Err(e) => Err(e),
            };
            match gone {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(unlinkat(at, name, UnlinkatFlags::RemoveDir)?)
    }
}

/// Systems without calls relative to an open folder keep the checked path (behaviour 18b).
#[cfg(not(unix))]
mod sys {
    use std::fs::{self, File};

    use super::*;

    pub type Folder = PathBuf;

    pub fn root(path: &Path) -> Result<Folder> {
        Ok(path.to_owned())
    }

    pub fn folder(at: &Folder, rel: &Path) -> Result<Folder> {
        let dir = at.join(rel);
        fs::read_dir(&dir).map(|_| dir)
    }

    pub fn open(at: &Folder, name: &OsStr) -> Result<File> {
        File::open(at.join(name))
    }

    pub fn create(at: &Folder, name: &OsStr) -> Result<File> {
        File::create_new(at.join(name))
    }

    pub fn append(at: &Folder, name: &OsStr) -> Result<File> {
        let mut options = fs::OpenOptions::new();
        options.create(true).append(true).open(at.join(name))
    }

    pub fn make_folder(at: &Folder, name: &OsStr) -> Result<()> {
        fs::create_dir(at.join(name))
    }

    pub fn stat(at: &Folder, name: &OsStr) -> Result<Meta> {
        let m = fs::symlink_metadata(at.join(name))?;
        Ok(Meta {
            kind: match m.file_type() {
                t if t.is_symlink() => "link",
                t if t.is_dir() => "dir",
                _ => "file",
            },
            regular: m.is_file(),
            len: m.len(),
            modified: m.modified().ok(),
            inode: None,
            permissions: m.permissions(),
        })
    }

    pub fn names(at: &Folder) -> Result<Vec<OsString>> {
        fs::read_dir(at)?.map(|e| Ok(e?.file_name())).collect()
    }

    pub fn kinds(at: &Folder) -> Result<Vec<(OsString, Kind)>> {
        let mut found = Vec::new();
        for entry in fs::read_dir(at)? {
            let entry = entry?;
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let kind = match kind {
                k if k.is_dir() => Kind::Folder,
                k if k.is_file() => Kind::File,
                _ => Kind::Other,
            };
            found.push((entry.file_name(), kind));
        }
        Ok(found)
    }

    pub fn rename(from: &Folder, a: &OsStr, to: &Folder, b: &OsStr) -> Result<()> {
        fs::rename(from.join(a), to.join(b))
    }

    pub fn remove_file(at: &Folder, name: &OsStr) -> Result<()> {
        fs::remove_file(at.join(name))
    }

    pub fn remove_tree(at: &Folder, name: &OsStr) -> Result<()> {
        fs::remove_dir_all(at.join(name))
    }
}
