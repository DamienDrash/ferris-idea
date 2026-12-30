//! Ending agents together with what they started (`SPEC-0393` behaviours 11 and 14): stopped by the
//! person, with their host, or because the program quits. Asked first, killed then, and never
//! waited for without limit.
//!
//! While an agent is being ended it is not reaped: until then the system keeps its process number,
//! so nothing sent to it can reach another program ([`super::tree`] has the rest of that rule).
//! What an agent shares with others is not below it and goes on: a container belongs to the
//! container service, a language server to the Ferris IDEA that started it. On Linux the sandbox's PID
//! namespace ends everything inside it with the agent as well; on Windows no agent is hosted
//! until a sandbox exists there (`SPEC-0347` behaviour 6), so there is no process to end.

#[cfg(unix)]
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::{AgentHost, Ended, HOSTS, Hosted, lock};

/// How long a killed process may take to be gone; it is not waited for any longer.
pub const KILL_LIMIT: Duration = Duration::from_millis(800);
/// The pause between two looks.
const LOOK: Duration = Duration::from_millis(100);
/// How long the system may take to list the processes.
#[cfg(unix)]
const LIST_LIMIT: Duration = Duration::from_millis(400);
/// In the transcript of an agent that ended because the program quit.
const QUIT: &str = "Ferris IDEA was quit; this session was stopped.";
/// In the transcript of an agent that ended because its project's window closed.
const CLOSED: &str = "The project's window was closed; this session was stopped.";

/// How long an agent and what it started may take to end by themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grace {
    /// After the end of its input.
    pub input: Duration,
    /// After SIGTERM, which what it started gets as soon as the agent itself has ended.
    pub term: Duration,
}

impl Grace {
    /// Stop: 3 s in all (behaviour 11).
    pub const STOP: Self = Self {
        input: Duration::from_secs(2),
        term: Duration::from_secs(1),
    };
    /// Quitting: with [`KILL_LIMIT`] well within the deadline of a signal (behaviour 14).
    pub const QUIT: Self = Self {
        input: Duration::from_millis(1200),
        term: Duration::from_millis(500),
    };
    /// At once.
    pub const NONE: Self = Self {
        input: Duration::ZERO,
        term: Duration::ZERO,
    };
}

/// Whether this process ends its agents whichever way it ends.
static OWN_GROUPS: AtomicBool = AtomicBool::new(false);

/// Declares that this process ends its agents itself whichever way it ends, as the window and the
/// servers do. Only then does each agent lead a process group of its own: Ctrl+C in a terminal does
/// not reach it there, so a program that does not catch the signal keeps its agents in its own group.
pub fn agents_end_with_this_process() {
    OWN_GROUPS.store(true, Ordering::SeqCst);
}

/// Whether an agent started now leads a process group of its own.
pub(super) fn in_own_group() -> bool {
    OWN_GROUPS.load(Ordering::SeqCst)
}

/// The part of a hosted agent that ending it needs.
#[derive(Debug, Default)]
pub(super) struct Ending {
    /// How many are ending it now; it is not reaped meanwhile. Changed under the lock of its child.
    held: AtomicU32,
    /// It was reaped: its process number may mean another program. Set under the same lock.
    reaped: AtomicBool,
    /// What was seen of its processes; two that end it at once share it.
    #[cfg(unix)]
    tree: Mutex<Option<super::tree::Tree>>,
}

impl Hosted {
    /// Whether and how its process ended; reaps it, but never while somebody ends it.
    pub(super) fn reap(&self) -> std::io::Result<Option<Ended>> {
        let mut child = lock(&self.child);
        if self.ending.held.load(Ordering::SeqCst) > 0 {
            return Ok(None);
        }
        let ended = child.ended();
        if matches!(ended, Ok(Some(_))) {
            self.ending.reaped.store(true, Ordering::SeqCst);
        }
        ended
    }

    /// Ends it and what it started: `ask` closes its input, then comes SIGTERM, then SIGKILL, as
    /// soon as `grace` says. Answers what could not be ended. Takes at most the grace, [`KILL_LIMIT`]
    /// and one listing of the processes more. Without effect once it was reaped.
    pub(super) fn end_tree(&self, grace: Grace, ask: impl FnOnce()) -> Vec<u32> {
        {
            let mut child = lock(&self.child);
            if self.pid == 0 {
                // Elsewhere, in a container of its own: its server ends it as a whole.
                drop(child);
                ask();
                if grace.input > Duration::ZERO && self.elsewhere_ended(grace.input + grace.term) {
                    return Vec::new();
                }
                lock(&self.child).kill();
                return Vec::new();
            }
            if self.ending.reaped.load(Ordering::SeqCst) {
                drop(child);
                ask();
                return Vec::new();
            }
            self.ending.held.fetch_add(1, Ordering::SeqCst);
            // Without a list of processes only the agent itself can be ended.
            #[cfg(not(unix))]
            child.kill();
            #[cfg(unix)]
            let _ = &mut child;
        }
        #[cfg(unix)]
        let left = self.end_held(grace, ask);
        #[cfg(not(unix))]
        let left = {
            ask();
            Vec::new()
        };
        let _child = lock(&self.child);
        self.ending.held.fetch_sub(1, Ordering::SeqCst);
        left
    }

    /// Whether an agent that runs elsewhere ended within `limit`.
    fn elsewhere_ended(&self, limit: Duration) -> bool {
        let until = Instant::now() + limit;
        while !self.ending.reaped.load(Ordering::SeqCst) {
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(LOOK);
        }
        true
    }

    /// Its processes that still run; `None` when the system does not list them in time.
    #[cfg(unix)]
    fn look(&self) -> Option<Vec<u32>> {
        let now = super::tree::table(LIST_LIMIT)?;
        Some(
            lock(&self.ending.tree)
                .get_or_insert_with(|| super::tree::Tree::of(self.pid))
                .look(&now, true),
        )
    }

    /// [`Self::end_tree`] while it is held.
    #[cfg(unix)]
    fn end_held(&self, grace: Grace, ask: impl FnOnce()) -> Vec<u32> {
        use nix::sys::signal::Signal;
        // Before it is asked: what it started is found while it is still there.
        let first = self.look();
        ask();
        let mut running = first;
        for (limit, signal) in [
            (grace.input, None),
            (grace.term, Some(Signal::SIGTERM)),
            (KILL_LIMIT, Some(Signal::SIGKILL)),
        ] {
            if limit.is_zero() {
                continue;
            }
            let until = Instant::now() + limit;
            let mut sent = Vec::new();
            loop {
                match (&running, signal) {
                    (Some(now), Some(signal)) => {
                        for pid in now {
                            // SIGKILL again for what was started since; SIGTERM once each.
                            if signal == Signal::SIGKILL || !sent.contains(pid) {
                                super::tree::signal(*pid, signal);
                                sent.push(*pid);
                            }
                        }
                    }
                    // Nothing listed: the agent itself is not reaped, so its numbers are its own.
                    (None, Some(signal)) => super::tree::signal_unlisted(self.pid, signal),
                    // Only the agent sees that its input ended; once it is gone the rest is asked.
                    (Some(now), None) if !now.contains(&self.pid) => break,
                    (_, None) => {}
                }
                if running.as_ref().is_some_and(Vec::is_empty) {
                    return Vec::new();
                }
                if Instant::now() >= until {
                    break;
                }
                std::thread::sleep(LOOK.min(until.saturating_duration_since(Instant::now())));
                running = self.look();
            }
        }
        running.unwrap_or_default()
    }

    /// Says in the transcript which processes could not be ended (behaviour 11).
    pub(super) fn name_left(&self, left: &[u32]) {
        if left.is_empty() {
            return;
        }
        let numbers: Vec<String> = left.iter().map(ToString::to_string).collect();
        let mut f = lock(&self.facts);
        f.push(
            "host",
            format!(
                "could not be ended and may still run: process {}",
                numbers.join(", ")
            ),
        );
        self.settle(&mut f);
    }

    /// Ends it without the person's Stop, and says `why` in its transcript: waiting requests are
    /// cancelled, never answered.
    pub(super) fn end_because(&self, why: &str, grace: Grace) {
        {
            let mut f = lock(&self.facts);
            if f.exited {
                return;
            }
            f.stopping = true;
            f.permissions.clear();
            f.push("host", why);
            self.settle(&mut f);
        }
        let left = self.end_tree(grace, || {
            // An agent that does not read may hold the lock through a full pipe: not waited for.
            if let Ok(mut stdin) = self.stdin.try_lock() {
                stdin.take();
            }
        });
        self.name_left(&left);
    }
}

/// Ends the agents of the project at `root`, whose window closed, side by side and without waiting:
/// the thread that is answered does, and holds the host meanwhile. Who else refers to that host, as
/// the sessions of the AI Chat window do for the life of the process, keeps no agent by it
/// (behaviour 2). A start still under way ends its agent itself, and none begins until
/// [`super::starting::project_opened`]; an agent of the project opened again is not touched.
pub fn end_agents_of(root: &std::path::Path) -> std::thread::JoinHandle<()> {
    let root = super::canon(root);
    // Before the list is read: a start that is not in it yet sees this.
    super::starting::project_closed(&root);
    let host = lock(&HOSTS)
        .iter()
        .find(|(r, _)| *r == root)
        .and_then(|(_, w)| w.upgrade());
    let agents = host.as_ref().map(|h| lock(&h.agents).clone());
    std::thread::spawn(move || {
        let _host = host;
        std::thread::scope(|s| {
            for h in agents.iter().flatten() {
                s.spawn(|| h.end_because(CLOSED, Grace::STOP));
            }
        });
    })
}

/// Ends every agent of this process, side by side, and lets none start any more. Returns at the
/// latest after `grace` and [`KILL_LIMIT`], and after a grace another second, whatever an agent does.
pub fn end_all_agents(grace: Grace) {
    // Before the lists are read: a start that is in none yet sees this.
    super::starting::quit();
    let hosts: Vec<_> = lock(&HOSTS)
        .iter()
        .filter_map(|(_, w)| w.upgrade())
        .collect();
    let (done, ended) = mpsc::channel::<()>();
    for h in hosts
        .iter()
        .flat_map(|h: &std::sync::Arc<AgentHost>| lock(&h.agents).clone())
    {
        let done = done.clone();
        std::thread::spawn(move || {
            h.end_because(QUIT, grace);
            let _ = done.send(());
        });
    }
    drop(done);
    let rest = if grace == Grace::NONE {
        Duration::ZERO
    } else {
        Duration::from_secs(1)
    };
    let until = Instant::now() + grace.input + grace.term + KILL_LIMIT + rest;
    // Ends early once every thread has let go of its sender.
    while ended
        .recv_timeout(until.saturating_duration_since(Instant::now()))
        .is_ok()
    {}
    super::starting::wait_for_unlisted(until);
}
