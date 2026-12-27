//! Owner-only files and folders on every supported system (`SPEC-0321` v6 behaviour 8a, ADR-0036
//! decisions 3.1 and 3.2).
//!
//! On Unix a private file has mode 0600 and a private folder 0700. On Windows the counterpart is a
//! protected access control list with one entry for the current user's SID, written by the crate
//! `ferris-idea-win-acl` (ADR-0036 D3, decided 2026-11-24); new files and folders get it when they
//! are made, not afterwards. On any other system every function here refuses with
//! [`not_private`], so nothing private is written where it cannot be protected; a branch that
//! silently skips the protection is not allowed (ADR-0036 decision 3.2).

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

/// The reason given where owner-only files cannot be made.
pub const NOT_PRIVATE: &str =
    "owner-only files and folders are not supported on this platform (ADR-0036)";

/// The error every private write fails with where owner-only files cannot be made.
pub fn not_private() -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, NOT_PRIVATE)
}

/// `Ok` where owner-only files and folders can be made (Unix and Windows); the [`not_private`]
/// error elsewhere. For callers that must refuse before they start, for example before a library
/// creates the file that [`restrict`] protects afterwards.
pub fn ensure_supported() -> io::Result<()> {
    if cfg!(any(unix, windows)) {
        Ok(())
    } else {
        Err(not_private())
    }
}

/// The system-wide configuration of `ssh` that another configuration may include. On Windows the file
/// its own `ssh` reads, and under the same condition: only administrators can change it. Its place
/// is asked of the system; `/etc/ssh` would be `C:\etc\ssh`, which any user can make
/// (`SPEC-0121` v9 behaviour 1b).
pub fn system_ssh_config() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    {
        use ferris_idea_win_acl::{SystemFolder, admin_only_file};
        let folder = SystemFolder::ProgramData.path().ok()?.join("ssh");
        admin_only_file(&folder, "ssh_config").ok()
    }
    #[cfg(not(windows))]
    {
        Some("/etc/ssh/ssh_config".into())
    }
}

/// Creates the new file `path`, readable and writable by its owner only, and opens it for reading
/// and writing. Fails if anything (a link included) is at `path`.
pub fn create_new(path: &Path) -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
    }
    #[cfg(windows)]
    {
        ferris_idea_win_acl::create_private_file(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Err(not_private())
    }
}

/// Opens `path` with `options`; a file it creates is owner-only from the start. On Unix an existing
/// file keeps its mode (as with `open(2)`); on Windows an existing file is made owner-only, as no
/// mode bits tell otherwise. For `create_new` use [`create_new`].
pub fn open(path: &Path, options: &mut OpenOptions) -> io::Result<File> {
    #[cfg(unix)]
    {
        std::os::unix::fs::OpenOptionsExt::mode(options, 0o600);
        options.open(path)
    }
    #[cfg(windows)]
    {
        match ferris_idea_win_acl::create_private_file(path) {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        ferris_idea_win_acl::restrict_to_owner(path)?;
        options.open(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (path, options);
        Err(not_private())
    }
}

/// Creates `dir` and its missing parents owner-only (0700), and makes `dir` owner-only if it
/// exists. A folder of somebody else is refused; on Windows a link in its place too.
pub fn create_dir_all(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
    }
    #[cfg(windows)]
    {
        ferris_idea_win_acl::create_private_dir_all(dir)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = dir;
        Err(not_private())
    }
}

/// Creates the new folder `dir`, owner-only (0700) from the start. Fails if anything (a link
/// included) is at `dir`, or if the folder above it is missing.
pub fn create_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(dir)
    }
    #[cfg(windows)]
    {
        ferris_idea_win_acl::create_private_dir(dir)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = dir;
        Err(not_private())
    }
}

/// Makes the existing file (0600) or folder (0700) at `path` owner-only.
pub fn restrict(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if std::fs::metadata(path)?.is_dir() {
            0o700
        } else {
            0o600
        };
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
    }
    #[cfg(windows)]
    {
        ferris_idea_win_acl::restrict_to_owner(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Err(not_private())
    }
}

/// Whether nobody but the owner can reach `path`: no group or other bits on Unix; on Windows the
/// owner is the current user and the protected list has entries for that user only.
pub fn is_owner_only(path: &Path) -> io::Result<bool> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Ok(std::fs::metadata(path)?.permissions().mode() & 0o077 == 0)
    }
    #[cfg(windows)]
    {
        ferris_idea_win_acl::is_owner_only(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Err(not_private())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new folder below the temporary folder, removed when dropped.
    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos());
            let dir = std::env::temp_dir().join(format!(
                "ferris-idea-private-fs-{name}-{}-{nanos}",
                std::process::id()
            ));
            std::fs::create_dir(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn private_files_are_made_where_supported() {
        assert_eq!(ensure_supported().is_ok(), cfg!(any(unix, windows)));
        if ensure_supported().is_err() {
            assert_eq!(not_private().kind(), io::ErrorKind::Unsupported);
            return;
        }
        use std::io::Write;
        let dir = Scratch::new("made");
        let folder = dir.path().join("a").join("b");
        create_dir_all(&folder).unwrap();
        assert!(is_owner_only(&folder).unwrap());
        let single = folder.join("single");
        create_dir(&single).unwrap();
        assert!(is_owner_only(&single).unwrap());
        assert!(
            create_dir(&single).is_err(),
            "an existing folder is not taken"
        );
        let file = folder.join("secret");
        create_new(&file).unwrap().write_all(b"x").unwrap();
        assert!(is_owner_only(&file).unwrap());
        assert!(
            create_new(&file).is_err(),
            "an existing file is not replaced"
        );
        let other = folder.join("log");
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        open(&other, &mut options).unwrap().write_all(b"y").unwrap();
        assert!(is_owner_only(&other).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn restrict_takes_away_what_others_could_do() {
        use std::os::unix::fs::PermissionsExt;
        let dir = Scratch::new("restrict");
        let file = dir.path().join("f");
        std::fs::write(&file, "x").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!is_owner_only(&file).unwrap());
        restrict(&file).unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        restrict(dir.path()).unwrap();
        let mode = std::fs::metadata(dir.path()).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }
}
