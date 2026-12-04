//! Job objects: a process and every process it starts, stopped together (ADR-0036 phase W2,
//! decision E1 of 2026-12-03). The Windows counterpart of a Unix process group and `killpg`.
//!
//! A [`Job`] is anonymous and its handle is not inherited, so no started process can reach it. It
//! is made with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: when the last handle closes (the `Job` is
//! dropped, or the IDE ends in any way, a crash included) Windows ends every process still in it.
//! A process started by a process in the job is in the job too.
//!
//! Limit: a child is assigned right after it was started, so a process it starts in that first
//! moment stays outside the job. The standard library offers no way to start a process suspended
//! and resume it; the window is a few system calls long.

use std::io;
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::Child;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectBasicAccountingInformation, JobObjectExtendedLimitInformation,
    QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
};

/// A job object whose processes end when it is dropped.
#[derive(Debug)]
pub struct Job(OwnedHandle);

impl Job {
    /// Creates an empty job that ends its processes when the last handle to it closes.
    pub fn new() -> io::Result<Job> {
        // SAFETY: null attributes (default security, handle not inherited) and a null name (an
        // anonymous job) are allowed by CreateJobObjectW; it returns a new handle or null.
        let raw = unsafe { CreateJobObjectW(null(), null()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is a valid handle that nothing else owns; `OwnedHandle` closes it once.
        let job = Job(unsafe { OwnedHandle::from_raw_handle(raw) });
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: the handle is valid; the pointer and length describe `limits`, the structure
        // the information class `JobObjectExtendedLimitInformation` expects, alive for the call.
        let ok = unsafe {
            SetInformationJobObject(
                job.handle(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }

    /// Puts `child` (and from then on every process it starts) into the job. Fails when the
    /// child belongs to a job that does not allow nesting.
    pub fn assign(&self, child: &Child) -> io::Result<()> {
        // SAFETY: both handles are valid for the call: the job's is owned by `self`, the process
        // handle by `child`, which is borrowed for the call.
        let ok = unsafe { AssignProcessToJobObject(self.handle(), child.as_raw_handle()) };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Ends every process in the job at once with `exit_code` (as `killpg` with `SIGKILL`).
    pub fn terminate(&self, exit_code: u32) -> io::Result<()> {
        // SAFETY: the job's handle is valid for the call.
        let ok = unsafe { TerminateJobObject(self.handle(), exit_code) };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// How many processes of the job are still running (as `killpg` with no signal asks).
    pub fn active_processes(&self) -> io::Result<u32> {
        let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // SAFETY: the handle is valid; the pointer and length describe `info`, the structure
        // the information class `JobObjectBasicAccountingInformation` writes, alive for the call;
        // the returned length is not needed, so its pointer is null as the call allows.
        let ok = unsafe {
            QueryInformationJobObject(
                self.handle(),
                JobObjectBasicAccountingInformation,
                (&raw mut info).cast(),
                size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(info.ActiveProcesses)
    }

    fn handle(&self) -> HANDLE {
        self.0.as_raw_handle()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    /// A `cmd.exe` that starts a second, hidden `cmd.exe` and both wait about a minute.
    fn tree() -> Child {
        Command::new("cmd.exe")
            .args([
                "/c",
                "start /b cmd.exe /c ping -n 60 127.0.0.1 >NUL & ping -n 60 127.0.0.1 >NUL",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    /// Waits until the job has `n` processes or more, at most ten seconds.
    fn wait_for(job: &Job, n: u32) -> u32 {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let active = job.active_processes().unwrap();
            if active >= n || Instant::now() > until {
                return active;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn terminate_ends_the_child_and_what_it_started() {
        let job = Job::new().unwrap();
        assert_eq!(job.active_processes().unwrap(), 0);
        let mut child = tree();
        job.assign(&child).unwrap();
        assert!(
            wait_for(&job, 2) >= 2,
            "the grandchild did not join the job"
        );
        job.terminate(1).unwrap();
        assert_eq!(child.wait().unwrap().code(), Some(1));
        let until = Instant::now() + Duration::from_secs(10);
        while job.active_processes().unwrap() > 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(job.active_processes().unwrap(), 0);
    }

    #[test]
    fn dropping_the_job_ends_its_processes() {
        let job = Job::new().unwrap();
        let mut child = tree();
        job.assign(&child).unwrap();
        drop(job);
        let until = Instant::now() + Duration::from_secs(10);
        while child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < until, "the child outlived its job");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
