//! The program of a local terminal, also for one who ends it from another thread
//! (`SPEC-0393` behaviours 34 and 38). While it is held it is not reaped, so its process number keeps
//! meaning it and nothing sent to that number can reach another program.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use portable_pty::Child;

use crate::session::{Master, foreground_group};

struct State {
    child: Box<dyn Child + Send + Sync>,
    /// How many are ending it now.
    held: u32,
    /// Its exit code, once it was reaped.
    exit: Option<u32>,
    /// Its terminal is gone, so nobody else asks for its end.
    left: bool,
}

struct Shared {
    pid: Option<u32>,
    master: Weak<Mutex<Box<dyn portable_pty::MasterPty + Send>>>,
    state: Mutex<State>,
}

/// The program that leads a local terminal: the shell or the command.
#[derive(Clone)]
pub struct Process(Arc<Shared>);

/// Keeps a [`Process`] from being reaped until it is dropped.
pub struct Hold(Process);

impl Process {
    pub(crate) fn new(child: Box<dyn Child + Send + Sync>, master: &Master) -> Self {
        Self(Arc::new(Shared {
            pid: child.process_id(),
            master: Arc::downgrade(master),
            state: Mutex::new(State {
                child,
                held: 0,
                exit: None,
                left: false,
            }),
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Its process number.
    pub fn pid(&self) -> Option<u32> {
        self.0.pid
    }

    /// Whether another program than the shell itself is in front of the terminal. False once the
    /// terminal is gone, and where the system does not tell.
    pub fn runs_in_front(&self) -> bool {
        let front = self.0.master.upgrade().and_then(|m| foreground_group(&m));
        let own = self.0.pid.and_then(|p| i32::try_from(p).ok());
        front.is_some() && front != own
    }

    /// Holds it for one who ends it; `None` when it was reaped, since its number may mean another
    /// program by now.
    pub fn hold(&self) -> Option<Hold> {
        let mut s = self.state();
        if s.exit.is_some() {
            return None;
        }
        s.held += 1;
        Some(Hold(self.clone()))
    }

    /// Its exit code once it ended, without waiting; not told while somebody ends it.
    pub fn exited(&self) -> Option<u32> {
        reap(&mut self.state())
    }

    pub(crate) fn kill(&self) -> std::io::Result<()> {
        let mut s = self.state();
        if s.exit.is_some() || s.held > 0 {
            // Reaped, or the holder ends it.
            return Ok(());
        }
        s.child.kill()
    }

    /// Its terminal goes: it ends, unless the one who holds it ends it anyway.
    pub(crate) fn leave(&self) {
        let mut s = self.state();
        s.left = true;
        if s.held == 0 && reap(&mut s).is_none() {
            let _ = s.child.kill();
        }
    }
}

fn reap(s: &mut State) -> Option<u32> {
    if s.exit.is_none() && s.held == 0 {
        s.exit = s.child.try_wait().ok().flatten().map(|e| e.exit_code());
    }
    s.exit
}

impl Drop for Hold {
    fn drop(&mut self) {
        let mut s = self.0.state();
        s.held -= 1;
        if s.left && s.held == 0 && reap(&mut s).is_none() {
            let _ = s.child.kill();
        }
    }
}
