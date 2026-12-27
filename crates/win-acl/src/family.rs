//! Which program is at the other end of a pipe: one of ours, or any other of the same user
//! (`SPEC-0353` v12 behaviour 12h). A job object marks a started program and everything it starts;
//! Windows keeps the mark, no program can take it on by itself.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null;

use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob,
};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};

/// A started program and every process it starts from then on. Ends nothing: that is
/// [`crate::Job`]'s work.
#[derive(Debug)]
pub struct Family(OwnedHandle);

impl Family {
    /// A family nobody belongs to yet.
    pub fn new() -> io::Result<Self> {
        // SAFETY: null attributes (default security, handle not inherited) and a null name (an
        // anonymous job, which no other program can open) are allowed; the result is checked.
        let raw = unsafe { CreateJobObjectW(null(), null()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is a valid handle that nothing else owns.
        Ok(Self(unsafe { OwnedHandle::from_raw_handle(raw) }))
    }

    /// Takes in the program with the process id `id`, whose handle the caller still holds, so the
    /// id cannot name another one.
    pub fn admit(&self, id: u32) -> io::Result<()> {
        // SAFETY: no pointers are passed; the result is checked.
        let raw = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, id) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is a valid handle that nothing else owns.
        let process = unsafe { OwnedHandle::from_raw_handle(raw) };
        // SAFETY: both handles are owned and valid for the call.
        if unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), process.as_raw_handle()) } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Whether `process`, a handle with the right to query it, belongs to the family.
    pub(crate) fn has(&self, process: &OwnedHandle) -> io::Result<bool> {
        let mut inside = 0;
        // SAFETY: both handles are valid for the call; `inside` is a valid out pointer.
        if unsafe { IsProcessInJob(process.as_raw_handle(), self.0.as_raw_handle(), &mut inside) }
            == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(inside != 0)
    }
}
