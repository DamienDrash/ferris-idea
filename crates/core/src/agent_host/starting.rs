//! A start that is under way while the program quits or the window of its project closes
//! (`SPEC-0393` AK-2, AK-4): nobody who ends the agents then finds its agent in the list yet, so the
//! start looks itself, last when its agent is listed and before anything is said to it. Whoever
//! ends the agents says so here first and reads the list afterwards: one of the two always sees it.

use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use super::lock;

/// What became of the window of a project in this process.
#[derive(Debug)]
struct Closed {
    root: PathBuf,
    /// How often it closed: a start from before is not one of the project opened again.
    times: u64,
    /// It is not open again.
    now: bool,
}

#[derive(Debug)]
struct State {
    /// Set for good once the program ends its agents to quit.
    quitting: bool,
    closed: Vec<Closed>,
    /// Starts that may have a process nobody else knows of yet.
    unlisted: usize,
}

static STATE: Mutex<State> = Mutex::new(State {
    quitting: false,
    closed: Vec::new(),
    unlisted: 0,
});
/// A start is no longer in `unlisted`.
static LISTED: Condvar = Condvar::new();

impl State {
    /// How often the window of `root` closed; refused while none may start there.
    fn look(&self, root: &Path) -> Result<u64, String> {
        if self.quitting {
            return Err("no agent starts any more: Ferris IDEA is quitting".into());
        }
        match self.closed.iter().find(|c| c.root == root) {
            Some(c) if c.now => Err("no agent starts: the project's window was closed".into()),
            c => Ok(c.map_or(0, |c| c.times)),
        }
    }
}

/// One start, from its first check until its agent is listed or ended.
#[derive(Debug)]
pub(super) struct Starting {
    root: PathBuf,
    times: u64,
    unlisted: bool,
}

impl Starting {
    /// Begins a start in the project at `root` (canonical); refused when its window is closed or
    /// the program quits.
    pub(super) fn begin(root: &Path) -> Result<Self, String> {
        let times = lock(&STATE).look(root)?;
        Ok(Self {
            root: root.to_path_buf(),
            times,
            unlisted: false,
        })
    }

    fn check(&self, state: &State) -> Result<(), String> {
        if state.look(&self.root)? != self.times {
            return Err("no agent starts: the project's window was closed meanwhile".into());
        }
        Ok(())
    }

    /// Whether its window and the program are still there.
    pub(super) fn go_on(&self) -> Result<(), String> {
        self.check(&lock(&STATE))
    }

    /// The last look before its process is made: from here on a quit waits for this start.
    pub(super) fn process(&mut self) -> Result<(), String> {
        let mut state = lock(&STATE);
        self.check(&state)?;
        if !self.unlisted {
            self.unlisted = true;
            state.unlisted += 1;
        }
        Ok(())
    }
}

impl Drop for Starting {
    fn drop(&mut self) {
        if self.unlisted {
            lock(&STATE).unlisted -= 1;
            LISTED.notify_all();
        }
    }
}

/// From now on no agent starts in this process.
pub(super) fn quit() {
    lock(&STATE).quitting = true;
}

/// Waits until no start has a process that only it knows of, at the latest until `until`.
pub(super) fn wait_for_unlisted(until: Instant) {
    let mut state = lock(&STATE);
    while state.unlisted > 0 {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        state = LISTED
            .wait_timeout(state, left)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
    }
}

/// The window of the project at `root` (canonical) closed: no agent starts there until
/// [`project_opened`].
pub(super) fn project_closed(root: &Path) {
    let closed = &mut lock(&STATE).closed;
    match closed.iter_mut().find(|c| c.root == root) {
        Some(c) => {
            c.times += 1;
            c.now = true;
        }
        None => closed.push(Closed {
            root: root.to_path_buf(),
            times: 1,
            now: true,
        }),
    }
}

/// The project at `root` has a window (again): agents may start there.
pub fn project_opened(root: &Path) {
    let root = super::canon(root);
    if let Some(c) = lock(&STATE).closed.iter_mut().find(|c| c.root == root) {
        c.now = false;
    }
}
