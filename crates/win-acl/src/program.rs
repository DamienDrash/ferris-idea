//! A program of this Windows that only its administrators can change (`SPEC-0353` v13 behaviour 12h step
//! 3): where the system keeps its programs, asked of Windows itself and not of an environment
//! variable, and the check of who may change what lies there.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::MetadataExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Security::Authorization::SE_FILE_OBJECT;
use windows_sys::Win32::Security::{ACCESS_ALLOWED_ACE, ACE_HEADER, GetAce};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, READ_CONTROL};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{
    FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_System, SHGetKnownFolderPath,
};

use crate::admin_rights::{ALLOWED, Entry, who_else_may_change};
use crate::sys::{Sid, open_for_security, security_of};

/// A folder whose place Windows itself knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemFolder {
    /// `C:\ProgramData`, where any user can make new files and folders.
    ProgramData,
    /// `C:\Program Files`.
    ProgramFiles,
    /// `C:\Windows\System32`.
    System,
}

impl SystemFolder {
    /// Where it is, as the system says. No environment variable takes part.
    pub fn path(self) -> io::Result<PathBuf> {
        let id = match self {
            Self::ProgramData => &FOLDERID_ProgramData,
            Self::ProgramFiles => &FOLDERID_ProgramFiles,
            Self::System => &FOLDERID_System,
        };
        let mut text = null_mut();
        // SAFETY: `id` is a constant GUID; no flags and no token (the current user) are allowed;
        // `text` is a valid out pointer.
        let code = unsafe { SHGetKnownFolderPath(id, 0, null_mut(), &mut text) };
        let path = if code >= 0 && !text.is_null() {
            // SAFETY: on success `text` is a string that ends in NUL; it is read up to there.
            let path = unsafe {
                let len = (0..).take_while(|i| *text.add(*i) != 0).count();
                OsString::from_wide(std::slice::from_raw_parts(text, len))
            };
            Ok(PathBuf::from(path))
        } else {
            Err(io::Error::from_raw_os_error(code))
        };
        // SAFETY: the call allocated `text`, or left it null, which is allowed; it is freed once,
        // also after an error, as its documentation asks.
        unsafe { CoTaskMemFree(text.cast()) };
        path
    }
}

/// The program `<root>\<folder>\<name>`, if only administrators, SYSTEM and TrustedInstaller can
/// change it: `root`, the folder and everything directly in it (a program loads its libraries from
/// there) belong to one of them, give nobody else a right beyond reading and running, and are no
/// links. The error says what is missing or who else may change what.
pub fn admin_only_program(root: &Path, folder: &str, name: &str) -> io::Result<PathBuf> {
    let folder = root.join(folder);
    let program = folder.join(name);
    if !std::fs::symlink_metadata(&program)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "it is no file"));
    }
    // From the outside in: once a folder has passed, nobody else can put anything new into it.
    check_admin_only(root)?;
    check_admin_only(&folder)?;
    for entry in std::fs::read_dir(&folder)? {
        check_admin_only(&entry?.path())?;
    }
    Ok(program)
}

/// The file `<folder>\<name>`, if only administrators, SYSTEM and TrustedInstaller can change it and
/// the folder. Whoever may make files above the folder can neither replace nor remove it then.
pub fn admin_only_file(folder: &Path, name: &str) -> io::Result<PathBuf> {
    let file = folder.join(name);
    check_admin_only(folder)?;
    check_admin_only(&file)?;
    if !std::fs::symlink_metadata(&file)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "it is no file"));
    }
    Ok(file)
}

/// Refuses `path` when it is a link or somebody else can change it.
fn check_admin_only(path: &Path) -> io::Result<()> {
    let refuse = |why: &str| {
        let text = format!("{}: {why}", path.display());
        Err(io::Error::new(io::ErrorKind::PermissionDenied, text))
    };
    let file = open_for_security(path, READ_CONTROL)?;
    if file.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return refuse("it is a link");
    }
    // SAFETY: the handle is open with READ_CONTROL while `file` lives.
    let (_descriptor, owner, dacl) =
        unsafe { security_of(file.as_raw_handle() as HANDLE, SE_FILE_OBJECT)? };
    if owner.is_null() {
        return refuse("it has no owner");
    }
    // SAFETY: `owner` is a valid SID inside `_descriptor`, which lives until the end.
    let owner = unsafe { Sid::copy(owner)? }.text()?;
    let mut entries = Vec::new();
    // SAFETY: `dacl` is null or a valid list inside `_descriptor`; its header is read only.
    let count = unsafe { dacl.as_ref() }.map(|acl| acl.AceCount);
    for index in 0..u32::from(count.unwrap_or_default()) {
        let mut ace: *mut core::ffi::c_void = null_mut();
        // SAFETY: `dacl` is a valid list with more than `index` entries; `ace` is a valid out pointer.
        if unsafe { GetAce(dacl, index, &mut ace) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: every entry starts with an ACE_HEADER, and `ace` points to one inside `dacl`.
        let header = unsafe { *ace.cast::<ACE_HEADER>() };
        let (mask, sid) = if header.AceType == ALLOWED {
            let allowed = ace.cast::<ACCESS_ALLOWED_ACE>();
            // SAFETY: an entry of this type is an ACCESS_ALLOWED_ACE whose SID starts at `SidStart`
            // and lies inside the entry; the mask is copied, the SID's address goes to a copy.
            unsafe {
                let sid = Sid::copy((&raw const (*allowed).SidStart).cast_mut().cast())?;
                ((*allowed).Mask, sid.text()?)
            }
        } else {
            (0, String::new())
        };
        entries.push(Entry {
            kind: header.AceType,
            flags: header.AceFlags,
            mask,
            sid,
        });
    }
    match who_else_may_change(&owner, count.is_some().then_some(&entries)) {
        None => Ok(()),
        Some(why) => refuse(&why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_folders_are_the_systems_whatever_the_environment_says() {
        // Again in a process of its own, whose parent has set the variables.
        const CHILD: &str = "FERRIS_IDEA_TEST_FOLDERS";
        let folders = [SystemFolder::ProgramFiles, SystemFolder::System];
        let now = folders.map(|f| f.path().unwrap().display().to_string());
        if std::env::var_os(CHILD).is_some() {
            println!("folders={}", now.join("|"));
            return;
        }
        assert!(now[1].to_lowercase().ends_with(r"\system32"), "{now:?}");
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "--nocapture"])
            .arg(
                "program::tests::the_program_folders_are_the_systems_whatever_the_environment_says",
            )
            .env(CHILD, "1")
            .envs(["ProgramFiles", "ProgramW6432", "windir"].map(|k| (k, r"C:\Users\Public")))
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            said.contains(&format!("folders={}", now.join("|"))),
            "{said}"
        );
    }

    #[test]
    fn a_program_of_windows_is_the_administrators_alone() {
        let system = SystemFolder::System.path().unwrap();
        // Part of every Windows, in a folder of its own.
        let found = admin_only_program(&system, r"WindowsPowerShell\v1.0", "powershell.exe");
        assert!(found.unwrap().starts_with(&system));
        let shell = admin_only_file(&system.join(r"WindowsPowerShell\v1.0"), "powershell.exe");
        assert!(shell.unwrap().starts_with(&system));
        check_admin_only(&SystemFolder::ProgramFiles.path().unwrap()).unwrap();
    }

    #[test]
    fn a_program_the_user_can_change_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("OpenSSH");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("ssh_config"), "").unwrap();
        let e = admin_only_file(&folder, "ssh_config").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied, "{e}");
        let missing = admin_only_program(dir.path(), "OpenSSH", "ssh.exe").unwrap_err();
        assert_eq!(missing.kind(), io::ErrorKind::NotFound);
        std::fs::write(folder.join("ssh.exe"), "x").unwrap();
        let e = admin_only_program(dir.path(), "OpenSSH", "ssh.exe").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied, "{e}");
        for path in [folder.join("ssh.exe"), folder] {
            let e = check_admin_only(&path).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::PermissionDenied, "{e}");
        }
    }
}
