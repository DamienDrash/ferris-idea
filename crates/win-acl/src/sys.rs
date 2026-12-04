//! The Win32 security calls. With `job.rs`, every `unsafe` block of the workspace's own code is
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
    GetSecurityInfo, SE_FILE_OBJECT, SetSecurityInfo,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_FLAGS, ACE_HEADER, ACL, ACL_REVISION, AddAccessAllowedAceEx,
    CONTAINER_INHERIT_ACE, CopySid, DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetLengthSid,
    GetSecurityDescriptorControl, GetTokenInformation, InitializeAcl, InitializeSecurityDescriptor,
    IsValidSid, OBJECT_INHERIT_ACE, OWNER_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SE_DACL_PROTECTED,
    SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR, SetSecurityDescriptorControl,
    SetSecurityDescriptorDacl, SetSecurityDescriptorOwner, TOKEN_QUERY, TOKEN_USER, TokenUser,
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
    let mut owner: PSID = null_mut();
    let mut dacl: *mut ACL = null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: the handle is open with READ_CONTROL while `file` lives; the out pointers are valid
    // locals; group and SACL are not asked for, so their pointers may be null.
    let code = unsafe {
        GetSecurityInfo(
            file.as_raw_handle() as HANDLE,
            SE_FILE_OBJECT,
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
    let descriptor = LocalDescriptor(descriptor);
    let user = current_user()?;
    // SAFETY: `owner` and `dacl` point into `descriptor`, which `GetSecurityInfo` allocated and
    // which is freed only when `descriptor` drops at the end of this function.
    unsafe { owner_only(descriptor.0, owner, dacl, &user) }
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
fn open_for_security(path: &Path, access: u32) -> io::Result<File> {
    std::fs::OpenOptions::new()
        .access_mode(access)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
}

/// `path` as a NUL-terminated wide string; a NUL inside it is refused.
fn wide(path: &Path) -> io::Result<Vec<u16>> {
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
struct Sid {
    bytes: Vec<u32>,
    len: u32,
}

impl Sid {
    /// The SID for calls that take a `PSID`; none of the calls used here writes through it.
    fn as_psid(&self) -> PSID {
        self.bytes.as_ptr().cast_mut().cast()
    }

    /// Copies the SID at `sid`.
    ///
    /// # Safety
    ///
    /// `sid` points to a SID that stays valid during the call (it is checked for validity).
    unsafe fn copy(sid: PSID) -> io::Result<Sid> {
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
fn current_user() -> io::Result<Sid> {
    let mut token: HANDLE = null_mut();
    // SAFETY: `GetCurrentProcess` returns a pseudo handle that needs no closing; `token` is a
    // valid out pointer.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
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
            TokenUser,
            null_mut(),
            0,
            &mut len,
        )
    };
    if (len as usize) < size_of::<TOKEN_USER>() {
        return Err(io::Error::last_os_error());
    }
    // u64 elements: aligned for TOKEN_USER, which starts with a pointer.
    let mut buffer = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: `buffer` holds at least `len` bytes, aligned for TOKEN_USER; the handle is open.
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle() as HANDLE,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            len,
            &mut len,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: on success `buffer` starts with a TOKEN_USER, whose SID points into `buffer`, which
    // lives until the copy is made.
    unsafe { Sid::copy((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid) }
}

/// An access control list with one entry: full control for one SID.
struct OwnerOnlyAcl(Vec<u32>);

impl OwnerOnlyAcl {
    fn new(user: &Sid, inherit: ACE_FLAGS) -> io::Result<Self> {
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
fn attributes(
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
struct LocalDescriptor(PSECURITY_DESCRIPTOR);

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
}
