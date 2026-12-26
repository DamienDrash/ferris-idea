//! Named pipes that only the current user can reach (ADR-0036 rule 3.3).
//!
//! The server's pipe carries the owner-only access list of `sys` from the first moment, takes no
//! client of another machine, is refused when its name exists already, and checks that every client
//! runs as the current user. The client checks that the pipe belongs to the current user before
//! anything is sent, and lets the server learn who it is but not act in its name.
//!
//! Every call has a time limit. The Win32 calls here are overlapped for that reason: the system may
//! use the buffer until the operation has ended, so each one is waited for, cancelled or not, before
//! its buffer is given back.

use std::io::{self, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::ptr::null;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::SECURITY_DESCRIPTOR;
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, OPEN_EXISTING,
    PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT, WaitNamedPipeW,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, WaitForSingleObject,
};

use crate::sys::{OwnerOnlyAcl, attributes, current_user, pipe_owner_is, user_of_process, wide};

/// Bytes the system keeps for each direction.
const BUFFER: u32 = 64 * 1024;
/// The most connections of one pipe at a time.
const INSTANCES: u32 = 16;
/// How long a write waits for the other side to read.
const WRITE_LIMIT: Duration = Duration::from_secs(30);
/// How long [`connect`] waits while every instance of the pipe is taken.
const BUSY_LIMIT: Duration = Duration::from_secs(5);

/// The full name of the pipe `name` on this machine; a name with a separator is refused, so no
/// name leads to another machine or another place.
fn full_name(name: &str) -> io::Result<Vec<u16>> {
    if name.is_empty() || name.contains(['\\', '/', ':']) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a pipe name",
        ));
    }
    wide(std::path::Path::new(&format!(r"\\.\pipe\{name}")))
}

/// The listening side of a pipe only the current user can reach.
#[derive(Debug)]
pub struct PipeListener {
    name: Vec<u16>,
    /// The instance the next client gets. There is always one, so nobody else can take the name.
    next: PipeStream,
}

impl PipeListener {
    /// Makes the pipe `name`; an error when a pipe of that name exists, whoever made it.
    pub fn bind(name: &str) -> io::Result<Self> {
        let name = full_name(name)?;
        let next = instance(&name, FILE_FLAG_FIRST_PIPE_INSTANCE)?;
        Ok(Self { name, next })
    }

    /// The next client, waited for at most `limit` ([`io::ErrorKind::TimedOut`] after that). A
    /// client of another user is refused.
    pub fn accept(&mut self, limit: Duration) -> io::Result<PipeStream> {
        let connected = self
            .next
            .overlapped(limit, |handle, operation| {
                // SAFETY: `handle` is the pipe instance `self.next` owns; `overlapped` keeps
                // `operation` alive until the call has ended.
                unsafe { ConnectNamedPipe(handle, operation) }
            })
            .map(|_| ())
            .or_else(|e| match e.raw_os_error() {
                // The client came between making the instance and waiting for it.
                Some(code) if code as u32 == ERROR_PIPE_CONNECTED => Ok(()),
                _ => Err(e),
            });
        if let Err(e) = &connected
            && e.kind() == io::ErrorKind::TimedOut
        {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let fresh = instance(&self.name, 0)?;
        let client = std::mem::replace(&mut self.next, fresh);
        connected?;
        client.check_client()?;
        Ok(client)
    }
}

/// One instance of the pipe `name` with the owner-only list.
fn instance(name: &[u16], first: u32) -> io::Result<PipeStream> {
    let user = current_user()?;
    let acl = OwnerOnlyAcl::new(&user, 0)?;
    let mut descriptor = SECURITY_DESCRIPTOR::default();
    let attributes = attributes(&mut descriptor, &user, &acl)?;
    // SAFETY: `name` ends in NUL (`wide`); `attributes` points to `descriptor`, which points to
    // `user` and `acl`, and all of them live until the call returns.
    let handle = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | first,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            INSTANCES,
            BUFFER,
            BUFFER,
            0,
            &attributes,
        )
    };
    PipeStream::own(handle)
}

/// Connects to the pipe `name` of this machine; refused when it belongs to another user.
pub fn connect(name: &str) -> io::Result<PipeStream> {
    let name = full_name(name)?;
    let started = Instant::now();
    loop {
        // SAFETY: `name` ends in NUL; no security attributes and no template are passed.
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                std::ptr::null_mut(),
            )
        };
        match PipeStream::own(handle) {
            Ok(stream) => {
                if !pipe_owner_is(stream.handle(), &current_user()?)? {
                    return Err(other_user("the pipe"));
                }
                return Ok(stream);
            }
            Err(e)
                if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                    && started.elapsed() < BUSY_LIMIT =>
            {
                // SAFETY: `name` ends in NUL. The result does not matter: the next round tries
                // again until the limit.
                unsafe { WaitNamedPipeW(name.as_ptr(), 200) };
            }
            Err(e) => return Err(e),
        }
    }
}

fn other_user(what: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("{what} belongs to another user"),
    )
}

/// One connection of a pipe, either side.
#[derive(Debug)]
pub struct PipeStream {
    handle: OwnedHandle,
    /// Milliseconds a read waits; [`INFINITE`] without a limit.
    read_limit: AtomicU32,
}

impl PipeStream {
    /// Takes over the handle a call has just returned, or its error.
    fn own(handle: HANDLE) -> io::Result<Self> {
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            // SAFETY: `handle` is valid, just returned, and owned by nothing else.
            handle: unsafe { OwnedHandle::from_raw_handle(handle as RawHandle) },
            read_limit: AtomicU32::new(INFINITE),
        })
    }

    fn handle(&self) -> HANDLE {
        self.handle.as_raw_handle() as HANDLE
    }

    /// How long a read waits at most; `None` waits without a limit.
    pub fn set_read_timeout(&self, limit: Option<Duration>) -> io::Result<()> {
        self.read_limit
            .store(limit.map_or(INFINITE, millis), Ordering::Relaxed);
        Ok(())
    }

    /// Refuses the client of a server's instance unless it runs as the current user. The access
    /// list has kept others out already; this is the second look of ADR-0036 rule 3.3.
    fn check_client(&self) -> io::Result<()> {
        let process = self.client()?;
        if !user_of_process(process.as_raw_handle() as HANDLE)?.is(&current_user()?) {
            return Err(other_user("the program at the other end"));
        }
        Ok(())
    }

    /// Whether the client of a server's instance belongs to `family`.
    pub fn client_is_of(&self, family: &crate::Family) -> io::Result<bool> {
        family.has(&self.client()?)
    }

    /// The process at the client's end, open for queries.
    fn client(&self) -> io::Result<OwnedHandle> {
        let mut pid = 0u32;
        // SAFETY: the handle is a connected pipe instance; `pid` is a valid out pointer.
        if unsafe { GetNamedPipeClientProcessId(self.handle(), &mut pid) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: no pointer is passed; the result is checked.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `process` is the valid handle just opened, owned by nothing else.
        Ok(unsafe { OwnedHandle::from_raw_handle(process as RawHandle) })
    }

    /// Starts an overlapped operation and waits for its end, at most `limit`; then it is cancelled.
    /// Returns the number of bytes. When this returns, the system uses neither the operation nor its
    /// buffer any more.
    fn overlapped(
        &self,
        limit: Duration,
        start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> i32,
    ) -> io::Result<usize> {
        // SAFETY: no attributes and no name; the result is checked.
        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `event` is the valid handle just made, owned by nothing else.
        let event = unsafe { OwnedHandle::from_raw_handle(event as RawHandle) };
        let mut operation = OVERLAPPED {
            hEvent: event.as_raw_handle() as HANDLE,
            ..Default::default()
        };
        if start(self.handle(), &mut operation) == 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
                return Err(e);
            }
        }
        // SAFETY: the event is open while `event` lives.
        let ended = unsafe { WaitForSingleObject(operation.hEvent, millis(limit)) };
        if ended != WAIT_OBJECT_0 {
            // SAFETY: `operation` is the one started above on this handle. It may have ended in the
            // meantime; the result below tells.
            unsafe { CancelIoEx(self.handle(), &operation) };
        }
        let mut count = 0u32;
        // SAFETY: as above; waiting (`1`) until the operation has ended or its cancellation is
        // through is what allows `operation` and the caller's buffer to go away afterwards.
        if unsafe { GetOverlappedResult(self.handle(), &operation, &mut count, 1) } == 0 {
            let e = io::Error::last_os_error();
            return Err(
                if e.raw_os_error() == Some(ERROR_OPERATION_ABORTED as i32) {
                    io::ErrorKind::TimedOut.into()
                } else {
                    e
                },
            );
        }
        Ok(count as usize)
    }
}

/// `limit` in milliseconds for the wait calls, never their value for "without a limit" unless it is
/// [`Duration::MAX`].
fn millis(limit: Duration) -> u32 {
    if limit == Duration::MAX {
        return INFINITE;
    }
    u32::try_from(limit.as_millis())
        .unwrap_or(INFINITE - 1)
        .min(INFINITE - 1)
}

impl Read for &PipeStream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        let len = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        let limit = match self.read_limit.load(Ordering::Relaxed) {
            INFINITE => Duration::MAX,
            ms => Duration::from_millis(ms.into()),
        };
        let at = buffer.as_mut_ptr();
        let read = self.overlapped(limit, |handle, operation| {
            // SAFETY: `at` points to `len` writable bytes of `buffer`, which is borrowed until
            // `overlapped` has seen the operation end; the count comes from the operation.
            unsafe { ReadFile(handle, at, len, std::ptr::null_mut(), operation) }
        });
        match read {
            // The other side has closed its end: the end of the stream, as for a socket.
            Err(e) if e.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) => Ok(0),
            other => other,
        }
    }
}

impl Write for &PipeStream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        let at = bytes.as_ptr();
        self.overlapped(WRITE_LIMIT, |handle, operation| {
            // SAFETY: `at` points to `len` readable bytes of `bytes`, borrowed until `overlapped`
            // has seen the operation end.
            unsafe { WriteFile(handle, at, len, std::ptr::null_mut(), operation) }
        })
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for PipeStream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        (&*self).read(buffer)
    }
}

impl Write for PipeStream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        (&*self).write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_secs(10);

    fn name(tag: &str) -> String {
        format!("ferris-idea-test-{tag}-{}", std::process::id())
    }

    #[test]
    fn both_sides_talk_and_the_answer_survives_the_server_s_end() {
        let name = name("talk");
        let mut listener = PipeListener::bind(&name).unwrap();
        let client = std::thread::spawn(move || {
            let mut stream = connect(&name).unwrap();
            stream.write_all(b"question\n").unwrap();
            let mut answer = String::new();
            stream.read_to_string(&mut answer).unwrap();
            answer
        });
        let mut server = listener.accept(LIMIT).unwrap();
        let mut question = [0u8; 9];
        server.read_exact(&mut question).unwrap();
        assert_eq!(&question, b"question\n");
        server.write_all(b"answer").unwrap();
        drop(server);
        assert_eq!(client.join().unwrap(), "answer");
    }

    #[test]
    fn a_name_is_taken_only_once_and_serves_several_clients() {
        let name = name("once");
        let mut listener = PipeListener::bind(&name).unwrap();
        assert!(PipeListener::bind(&name).is_err());
        for _ in 0..3 {
            let at = name.clone();
            let client = std::thread::spawn(move || connect(&at).map(drop));
            listener.accept(LIMIT).unwrap();
            client.join().unwrap().unwrap();
        }
        drop(listener);
        assert!(connect(&name).is_err());
    }

    #[test]
    fn the_pipe_carries_the_owner_only_list() {
        let name = name("list");
        let listener = PipeListener::bind(&name).unwrap();
        assert!(crate::sys::pipe_is_owner_only(listener.next.handle()).unwrap());
    }

    #[test]
    fn only_an_admitted_program_is_of_the_family() {
        let name = name("family");
        let mut listener = PipeListener::bind(&name).unwrap();
        let _client = connect(&name).unwrap();
        let server = listener.accept(LIMIT).unwrap();
        let (ours, other) = (crate::Family::new().unwrap(), crate::Family::new().unwrap());
        assert!(!server.client_is_of(&ours).unwrap());
        ours.admit(std::process::id()).unwrap();
        assert!(server.client_is_of(&ours).unwrap());
        assert!(!server.client_is_of(&other).unwrap());
    }

    #[test]
    fn waiting_ends_at_its_limit() {
        let name = name("limit");
        let mut listener = PipeListener::bind(&name).unwrap();
        let short = Duration::from_millis(50);
        let e = listener.accept(short).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::TimedOut);
        // The same instance still takes a client afterwards.
        let client = connect(&name).unwrap();
        let mut server = listener.accept(LIMIT).unwrap();
        server.set_read_timeout(Some(short)).unwrap();
        let e = server.read(&mut [0u8; 4]).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::TimedOut);
        drop(client);
    }

    #[test]
    fn a_name_leads_to_no_other_place() {
        for bad in ["", r"..\x", "a/b", r"\\host\pipe\x", "c:x"] {
            assert!(connect(bad).is_err(), "{bad}");
            assert!(PipeListener::bind(bad).is_err(), "{bad}");
        }
    }
}
