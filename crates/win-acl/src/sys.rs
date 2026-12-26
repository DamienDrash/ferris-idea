//! The Win32 security calls. With `job.rs`, `pipe.rs`, `family.rs` and `program.rs`, every `unsafe` block of the workspace's own code is
//! in this crate.

use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    ERROR_SUCCESS, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    GetSecurityInfo, SE_FILE_OBJECT, SE_KERNEL_OBJECT, SE_OBJECT_TYPE, SetSecurityInfo,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_FLAGS, ACE_HEADER, ACL, ACL_REVISION, AddAccessAllowedAceEx,
    CONTAINER_INHERIT_ACE, CopySid, DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetLengthSid,
    GetSecurityDescriptorControl, GetTokenInformation, InitializeAcl, InitializeSecurityDescriptor,
    IsValidSid, OBJECT_INHERIT_ACE, OWNER_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SE_DACL_PROTECTED,
    SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR, SetSecurityDescriptorControl,
    SetSecurityDescriptorDacl, SetSecurityDescriptorOwner, TOKEN_INFORMATION_CLASS, TOKEN_QUERY,
    TokenOwner, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateDirectoryW, CreateFileW, FILE_ALL_ACCESS, FILE_ATTRIBUTE_NORMAL,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, READ_CONTROL, WRITE_DAC, WRITE_OWNER,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// `ACCESS_ALLOWED_ACE_TYPE` of `winnt.h` (kept here so the crate needs no `SystemServices`).
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
/// `SECURITY_DESCRIPTOR_REVISION` of `winnt.h`.
const SECURITY_DESCRIPTOR_REVISION: u32 = 1;

/// Creates the new file `path` (it must not exist, a link in its place included) readable and
/// writable by the current user only, and opens it for reading and writing.
pub fn create_private_file(path: &Path) -> io::Result<File> {
    let name = wide(path)?;
    let user = current_user()?;
    let acl = OwnerOnlyAcl::new(&user, 0)?;
    let mut descriptor = SECURITY_DESCRIPTOR::default();
    let attributes = attributes(&mut descriptor, &user, &acl)?;
    // SAFETY: `name` ends in NUL; `attributes` points to `descriptor`, which points to `user` and
    // `acl`, and all three live until the call returns. No template handle is passed.
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            &attributes,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `handle` is the valid file handle just returned, owned by nothing else.
    Ok(File::from(unsafe {
        OwnedHandle::from_raw_handle(handle as RawHandle)
    }))
}

/// Creates the new folder `path` (its parent must exist) that only the current user can list,
/// enter or change. Files and folders made inside it later inherit that single entry.
pub fn create_private_dir(path: &Path) -> io::Result<()> {
    let name = wide(path)?;
    let user = current_user()?;
    let acl = OwnerOnlyAcl::new(&user, OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE)?;
    let mut descriptor = SECURITY_DESCRIPTOR::default();
    let attributes = attributes(&mut descriptor, &user, &acl)?;
    // SAFETY: as in `create_private_file`: `name` ends in NUL and everything `attributes` points
    // to lives until the call returns.
    if unsafe { CreateDirectoryW(name.as_ptr(), &attributes) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Replaces the access control list of the existing file or folder `path` with the owner-only one
/// and makes the current user its owner. A link or another reparse point is refused, not followed.
pub fn restrict_to_owner(path: &Path) -> io::Result<()> {
    let file = open_for_security(path, READ_CONTROL | WRITE_DAC | WRITE_OWNER)?;
    let meta = file.metadata()?;
    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is a link; its rights are not changed", path.display()),
        ));
    }
    let inherit = if meta.is_dir() {
        OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE
    } else {
        0
    };
    set_owner_only(&file, inherit)
}

/// Makes the existing folder `path` owner-only, as [`restrict_to_owner`], but only when it is this
/// user's: a link, a file and a folder of somebody else are refused and stay as they are, as the
/// owner check of the Unix side does. Looked at and changed through one handle, so nothing can be
/// put in its place in between; the list is read again afterwards.
pub fn claim_private_dir(path: &Path) -> io::Result<()> {
    let file = open_for_security(path, READ_CONTROL | WRITE_DAC | WRITE_OWNER)?;
    let meta = file.metadata()?;
    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 || !meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            "a link or a file, not a folder; refusing to use it",
        ));
    }
    let handle = file.as_raw_handle() as HANDLE;
    let is_own = {
        // SAFETY: the handle is open with READ_CONTROL while `file` lives.
        let (_descriptor, owner, _) = unsafe { security_of(handle, SE_FILE_OBJECT)? };
        // SAFETY: `owner` is null or a valid SID inside `_descriptor`, which lives until the end
        // of this block; the other SIDs are copies of this crate.
        !owner.is_null()
            && unsafe {
                EqualSid(owner, current_user()?.as_psid()) != 0
                    || EqualSid(owner, default_owner()?.as_psid()) != 0
            }
    };
    if !is_own {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "belongs to another user; refusing to use it",
        ));
    }
    // SAFETY: the handle is open with READ_CONTROL while `file` lives.
    if unsafe { handle_is_owner_only(handle, SE_FILE_OBJECT)? } {
        return Ok(());
    }
    set_owner_only(&file, OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE)?;
    // SAFETY: as before.
    if unsafe { handle_is_owner_only(handle, SE_FILE_OBJECT)? } {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "cannot be made private to this user here; refusing to use it",
        ))
    }
}

/// Gives `file`, open with WRITE_DAC and WRITE_OWNER, the owner-only list and the current user as
/// owner.
fn set_owner_only(file: &File, inherit: ACE_FLAGS) -> io::Result<()> {
    let user = current_user()?;
    let acl = OwnerOnlyAcl::new(&user, inherit)?;
    // SAFETY: the handle is open while `file` lives, with the rights the call needs; `user` and
    // `acl` are a valid SID and list that outlive the call; no group and no SACL are passed.
    let code = unsafe {
        SetSecurityInfo(
            file.as_raw_handle() as HANDLE,
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION
                | DACL_SECURITY_INFORMATION
                | PROTECTED_DACL_SECURITY_INFORMATION,
            user.as_psid(),
            null_mut(),
            acl.as_ptr(),
            null(),
        )
    };
    if code != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(code as i32));
    }
    Ok(())
}

/// Whether only the current user can reach the file or folder `path`: it is no link, its owner is
/// the current user, and its access control list is present, protected and has only entries that
/// allow something to the current user. Errors when `path` cannot be opened or read.
pub fn is_owner_only(path: &Path) -> io::Result<bool> {
    let file = open_for_security(path, READ_CONTROL)?;
    if file.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Ok(false);
    }
    // SAFETY: the handle is open with READ_CONTROL while `file` lives.
    unsafe { handle_is_owner_only(file.as_raw_handle() as HANDLE, SE_FILE_OBJECT) }
}

/// [`is_owner_only`] for an open pipe.
#[cfg(test)]
pub(crate) fn pipe_is_owner_only(pipe: HANDLE) -> io::Result<bool> {
    // SAFETY: the callers in `pipe.rs` pass the handle of a pipe they own.
    unsafe { handle_is_owner_only(pipe, SE_KERNEL_OBJECT) }
}

/// Whether the open pipe `pipe` belongs to `user`.
pub(crate) fn pipe_owner_is(pipe: HANDLE, user: &Sid) -> io::Result<bool> {
    // SAFETY: the callers in `pipe.rs` pass the handle of a pipe they own.
    let (_descriptor, owner, _) = unsafe { security_of(pipe, SE_KERNEL_OBJECT)? };
    // SAFETY: `owner` is null or a valid SID inside `_descriptor`, which lives until the end.
    Ok(!owner.is_null() && unsafe { EqualSid(owner, user.as_psid()) } != 0)
}

/// The checks of [`is_owner_only`] on an open handle.
///
/// # Safety
///
/// `handle` is open with READ_CONTROL during the call and of the kind `object`.
unsafe fn handle_is_owner_only(handle: HANDLE, object: SE_OBJECT_TYPE) -> io::Result<bool> {
    // SAFETY: as the caller guarantees.
    let (descriptor, owner, dacl) = unsafe { security_of(handle, object)? };
    let user = current_user()?;
    // SAFETY: `owner` and `dacl` point into `descriptor`, which is freed only when it drops at the
    // end of this function.
    unsafe { owner_only(descriptor.0, owner, dacl, &user) }
}

/// The security descriptor of `handle`, and the owner and access list inside it.
///
/// # Safety
///
/// As for [`handle_is_owner_only`]. The pointers are valid while the descriptor lives.
pub(crate) unsafe fn security_of(
    handle: HANDLE,
    object: SE_OBJECT_TYPE,
) -> io::Result<(LocalDescriptor, PSID, *mut ACL)> {
    let mut owner: PSID = null_mut();
    let mut dacl: *mut ACL = null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: the caller guarantees the handle; the out pointers are valid locals; group and SACL
    // are not asked for, so their pointers may be null.
    let code = unsafe {
        GetSecurityInfo(
            handle,
            object,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut descriptor,
        )
    };
    if code != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(code as i32));
    }
    Ok((LocalDescriptor(descriptor), owner, dacl))
}

/// The checks of [`is_owner_only`] on a security descriptor.
///
/// # Safety
///
/// `descriptor` is a valid security descriptor; `owner` is null or a valid SID and `dacl` null or
/// a valid access control list, both inside `descriptor` and alive during the call.
unsafe fn owner_only(
    descriptor: PSECURITY_DESCRIPTOR,
    owner: PSID,
    dacl: *const ACL,
    user: &Sid,
) -> io::Result<bool> {
    let mut control = 0u16;
    let mut revision = 0u32;
    // SAFETY: the caller guarantees `descriptor`; the out pointers are valid locals.
    if unsafe { GetSecurityDescriptorControl(descriptor, &mut control, &mut revision) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // A null list allows everyone everything; an unprotected one takes entries from the folder.
    if control & SE_DACL_PROTECTED == 0 || dacl.is_null() || owner.is_null() {
        return Ok(false);
    }
    // SAFETY: `owner` is a valid SID (caller) and `user` one this crate copied.
    if unsafe { EqualSid(owner, user.as_psid()) } == 0 {
        return Ok(false);
    }
    // SAFETY: `dacl` is a valid, non-null list (caller); its header is read only.
    let count = unsafe { (*dacl).AceCount };
    if count == 0 {
        return Ok(false);
    }
    for index in 0..u32::from(count) {
        let mut ace: *mut core::ffi::c_void = null_mut();
        // SAFETY: `index` is below the list's entry count; `ace` is a valid out pointer.
        if unsafe { GetAce(dacl, index, &mut ace) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: every entry starts with an ACE_HEADER, and `ace` points to one inside `dacl`.
        let header = unsafe { *ace.cast::<ACE_HEADER>() };
        if header.AceType != ACCESS_ALLOWED_ACE_TYPE {
            return Ok(false);
        }
        // SAFETY: an entry of type ACCESS_ALLOWED_ACE_TYPE is an ACCESS_ALLOWED_ACE whose SID
        // starts at `SidStart` and lies inside the entry; only its address is taken.
        let sid = unsafe { &raw const (*ace.cast::<ACCESS_ALLOWED_ACE>()).SidStart } as PSID;
        // SAFETY: `sid` is the entry's SID inside `dacl`, `user` a SID this crate copied.
        if unsafe { EqualSid(sid, user.as_psid()) } == 0 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Opens `path` itself (a link is not followed; a folder can be opened) with `access` only.
pub(crate) fn open_for_security(path: &Path, access: u32) -> io::Result<File> {
    std::fs::OpenOptions::new()
        .access_mode(access)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
}

/// `path` as a NUL-terminated wide string; a NUL inside it is refused.
pub(crate) fn wide(path: &Path) -> io::Result<Vec<u16>> {
    let mut name: Vec<u16> = path.as_os_str().encode_wide().collect();
    if name.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a path with a NUL character",
        ));
    }
    name.push(0);
    Ok(name)
}

/// A copy of a SID, in a buffer aligned for it.
pub(crate) struct Sid {
    bytes: Vec<u32>,
    len: u32,
}

impl Sid {
    /// Whether both name the same user.
    pub(crate) fn is(&self, other: &Sid) -> bool {
        // SAFETY: both are valid SIDs this crate copied.
        unsafe { EqualSid(self.as_psid(), other.as_psid()) != 0 }
    }

    /// Its text form, `S-1-…`.
    pub(crate) fn text(&self) -> io::Result<String> {
        let bytes: Vec<u8> = self.bytes.iter().flat_map(|w| w.to_ne_bytes()).collect();
        crate::admin_rights::sid_text(&bytes[..self.len as usize])
            .ok_or_else(|| io::Error::other("the system returned an invalid SID"))
    }

    /// The SID for calls that take a `PSID`; none of the calls used here writes through it.
    fn as_psid(&self) -> PSID {
        self.bytes.as_ptr().cast_mut().cast()
    }

    /// Copies the SID at `sid`.
    ///
    /// # Safety
    ///
    /// `sid` points to a SID that stays valid during the call (it is checked for validity).
    pub(crate) unsafe fn copy(sid: PSID) -> io::Result<Sid> {
        // SAFETY: the caller guarantees `sid` points to readable SID memory.
        if unsafe { IsValidSid(sid) } == 0 {
            return Err(io::Error::other("the system returned an invalid SID"));
        }
        // SAFETY: `sid` is a valid SID (checked above).
        let len = unsafe { GetLengthSid(sid) };
        let mut bytes = vec![0u32; (len as usize).div_ceil(4)];
        // SAFETY: `bytes` has room for `len` bytes and `sid` is valid.
        if unsafe { CopySid(len, bytes.as_mut_ptr().cast(), sid) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Sid { bytes, len })
    }
}

/// The SID of the user this process runs as.
pub(crate) fn current_user() -> io::Result<Sid> {
    // SAFETY: returns a pseudo handle that needs no closing.
    user_of_process(unsafe { GetCurrentProcess() })
}

/// The owner Windows gives what this process creates without naming one: the user, or for an
/// elevated administrator the group of administrators.
fn default_owner() -> io::Result<Sid> {
    // SAFETY: returns a pseudo handle that needs no closing.
    sid_of_token(unsafe { GetCurrentProcess() }, TokenOwner)
}

/// The SID of the user the process `process` runs as (an open handle with the right to query it).
pub(crate) fn user_of_process(process: HANDLE) -> io::Result<Sid> {
    sid_of_token(process, TokenUser)
}

/// The SID the token of `process` names as `class`, which is `TokenUser` or `TokenOwner`: the
/// answers to both start with the pointer to it.
fn sid_of_token(process: HANDLE, class: TOKEN_INFORMATION_CLASS) -> io::Result<Sid> {
    let mut token: HANDLE = null_mut();
    // SAFETY: the callers in this crate pass an open process handle; `token` is a valid out pointer.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `token` is the valid handle just opened, owned by nothing else; dropping it closes it.
    let token = unsafe { OwnedHandle::from_raw_handle(token as RawHandle) };
    let mut len = 0u32;
    // SAFETY: a size query: no buffer and length 0, `len` a valid out pointer. It fails with
    // ERROR_INSUFFICIENT_BUFFER by design; `len` is checked instead.
    unsafe {
        GetTokenInformation(
            token.as_raw_handle() as HANDLE,
            class,
            null_mut(),
            0,
            &mut len,
        )
    };
    if (len as usize) < size_of::<PSID>() {
        return Err(io::Error::last_os_error());
    }
    // u64 elements: aligned for TOKEN_USER and TOKEN_OWNER, which start with a pointer.
    let mut buffer = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: `buffer` holds at least `len` bytes, aligned for the answer; the handle is open.
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle() as HANDLE,
            class,
            buffer.as_mut_ptr().cast(),
            len,
            &mut len,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: on success `buffer` starts with a TOKEN_USER or TOKEN_OWNER, whose first field is a
    // SID pointer into `buffer`, which lives until the copy is made.
    unsafe { Sid::copy(*buffer.as_ptr().cast::<PSID>()) }
}

/// An access control list with one entry: full control for one SID.
pub(crate) struct OwnerOnlyAcl(Vec<u32>);

impl OwnerOnlyAcl {
    pub(crate) fn new(user: &Sid, inherit: ACE_FLAGS) -> io::Result<Self> {
        let size = size_of::<ACL>() + size_of::<ACCESS_ALLOWED_ACE>() - size_of::<u32>()
            + user.len as usize;
        let mut buffer = vec![0u32; size.div_ceil(4)];
        let bytes = u32::try_from(buffer.len() * 4).map_err(io::Error::other)?;
        // SAFETY: `buffer` is aligned for ACL and `bytes` long.
        if unsafe { InitializeAcl(buffer.as_mut_ptr().cast(), bytes, ACL_REVISION) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `buffer` holds the list just initialised, with room for this entry; `user` is a
        // valid SID that outlives the call.
        if unsafe {
            AddAccessAllowedAceEx(
                buffer.as_mut_ptr().cast(),
                ACL_REVISION,
                inherit,
                FILE_ALL_ACCESS,
                user.as_psid(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(buffer))
    }

    fn as_ptr(&self) -> *const ACL {
        self.0.as_ptr().cast()
    }
}

/// Fills `descriptor` with `user` as owner and `acl` as protected list, and returns attributes
/// that point to it. `descriptor`, `user` and `acl` must outlive every use of the result.
pub(crate) fn attributes(
    descriptor: &mut SECURITY_DESCRIPTOR,
    user: &Sid,
    acl: &OwnerOnlyAcl,
) -> io::Result<SECURITY_ATTRIBUTES> {
    let pointer: PSECURITY_DESCRIPTOR = (descriptor as *mut SECURITY_DESCRIPTOR).cast();
    // SAFETY: `pointer` is a SECURITY_DESCRIPTOR owned by the caller.
    if unsafe { InitializeSecurityDescriptor(pointer, SECURITY_DESCRIPTOR_REVISION) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `pointer` is initialised; `user` outlives the descriptor's use (documented above).
    if unsafe { SetSecurityDescriptorOwner(pointer, user.as_psid(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: as above, for `acl`.
    if unsafe { SetSecurityDescriptorDacl(pointer, 1, acl.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `pointer` is initialised; only the "protected" bit is set.
    if unsafe { SetSecurityDescriptorControl(pointer, SE_DACL_PROTECTED, SE_DACL_PROTECTED) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: pointer,
        bInheritHandle: 0,
    })
}

/// A security descriptor allocated by the system, freed with `LocalFree`.
pub(crate) struct LocalDescriptor(PSECURITY_DESCRIPTOR);

impl Drop for LocalDescriptor {
    fn drop(&mut self) {
        // SAFETY: the descriptor was allocated by `GetSecurityInfo` and is freed only here, once.
        unsafe { LocalFree(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_private_file_is_owner_only_and_writable() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secret.txt");
        let mut f = create_private_file(&path).unwrap();
        f.write_all(b"x").unwrap();
        drop(f);
        assert!(is_owner_only(&path).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), b"x");
    }

    #[test]
    fn an_existing_file_is_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("there.txt");
        std::fs::write(&path, "old").unwrap();
        let e = create_private_file(&path).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
    }

    #[test]
    fn a_file_with_inherited_rights_is_not_owner_only_until_restricted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plain.txt");
        std::fs::write(&path, "x").unwrap();
        assert!(!is_owner_only(&path).unwrap());
        restrict_to_owner(&path).unwrap();
        assert!(is_owner_only(&path).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "x");
    }

    #[test]
    fn files_in_a_private_folder_are_reachable_by_the_owner_only() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("private");
        create_private_dir(&folder).unwrap();
        assert!(is_owner_only(&folder).unwrap());
        let inner = folder.join("inner.txt");
        std::fs::write(&inner, "x").unwrap();
        // Inherited from the folder: one entry for the user, though not protected on its own.
        restrict_to_owner(&inner).unwrap();
        assert!(is_owner_only(&inner).unwrap());
    }

    #[test]
    fn the_private_list_has_one_entry_for_the_current_user() {
        let user = current_user().unwrap();
        let acl = OwnerOnlyAcl::new(&user, 0).unwrap();
        // SAFETY: `acl` is a list this test just built.
        assert_eq!(unsafe { (*acl.as_ptr()).AceCount }, 1);
    }

    #[test]
    fn a_missing_file_is_an_error_not_a_yes() {
        let dir = tempfile::tempdir().unwrap();
        assert!(is_owner_only(&dir.path().join("missing")).is_err());
    }

    #[test]
    fn nested_folders_are_made_private() {
        let dir = tempfile::tempdir().unwrap();
        let deep = dir.path().join("a").join("b");
        crate::create_private_dir_all(&deep).unwrap();
        assert!(is_owner_only(&dir.path().join("a")).unwrap());
        assert!(is_owner_only(&deep).unwrap());
        // Again on an existing folder: no error, still private.
        crate::create_private_dir_all(&deep).unwrap();
        assert!(is_owner_only(&deep).unwrap());
    }

    /// SPEC-0321 v16 AK-40: an own folder with wider rights is narrowed; a junction, a file and a
    /// folder of somebody else are refused.
    #[test]
    fn only_an_own_folder_is_claimed() {
        let dir = tempfile::tempdir().unwrap();
        let own = dir.path().join("own");
        std::fs::create_dir(&own).unwrap();
        assert!(!is_owner_only(&own).unwrap());
        claim_private_dir(&own).unwrap();
        assert!(is_owner_only(&own).unwrap());

        let target = dir.path().join("target");
        std::fs::create_dir(&target).unwrap();
        let link = dir.path().join("link");
        // A junction needs no special right, a symbolic link does.
        let made = std::process::Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J"])
            .args([&link, &target])
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
        assert!(claim_private_dir(&link).is_err());
        assert!(crate::create_private_dir_all(&link).is_err());
        assert!(!is_owner_only(&target).unwrap(), "the target is untouched");

        let file = dir.path().join("file");
        std::fs::write(&file, "x").unwrap();
        assert!(claim_private_dir(&file).is_err());

        // The Windows folder belongs to TrustedInstaller, for administrators too.
        let windows = std::env::var_os("SystemRoot").unwrap();
        assert!(claim_private_dir(Path::new(&windows)).is_err());
        assert!(!is_owner_only(Path::new(&windows)).unwrap());
    }
}
