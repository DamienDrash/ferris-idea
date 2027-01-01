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

#[cfg(unix)]
use super::looks::{Lists, Looks, Seen};
use super::{AgentHost, Ended, HOSTS, Hosted, lock};

/// How long a killed process may take to be gone; it is not waited for any longer.
pub const KILL_LIMIT: Duration = Duration::from_millis(800);
/// The pause between two looks at an agent elsewhere.
const LOOK: Duration = Duration::from_millis(100);
/// How long a signal waits for a new list of the processes before the agent's own group gets it, and
/// how long ago a list may have been asked for that is taken for a new one.
#[cfg(unix)]
const LIST_LIMIT: Duration = Duration::from_millis(400);
/// What is left of the time at the end, so that the last signal is sent before the program is gone.
#[cfg(unix)]
const SPARE: Duration = Duration::from_millis(200);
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
    /// How much later all that may come when the system is slow to list what the agent started.
    pub list: Duration,
}

impl Grace {
    /// Stop: 3 s in all (behaviour 11), also with a slow list.
    pub const STOP: Self = Self {
        input: Duration::from_secs(2),
        term: Duration::from_secs(1),
        list: Duration::ZERO,
    };
    /// Quitting: with [`KILL_LIMIT`] well within the deadline of a signal (behaviour 14).
    pub const QUIT: Self = Self {
        input: Duration::from_millis(1200),
        term: Duration::from_millis(500),
        list: Duration::from_secs(1),
    };
    /// Nobody is asked: killed as soon as it is known what the agent started.
    pub const AT_ONCE: Self = Self {
        input: Duration::ZERO,
        term: Duration::ZERO,
        list: Duration::from_secs(2),
    };
    /// As [`Self::AT_ONCE`], but with no time for a slow list: a deadline has passed.
    pub const NONE: Self = Self {
        input: Duration::ZERO,
        term: Duration::ZERO,
        list: Duration::ZERO,
    };

    /// The most that ending takes.
    pub(super) fn whole(self) -> Duration {
        let list = if self.list.is_zero() && !self.input.is_zero() {
            // The kill is not late, but it may take another list to find all it has to reach.
            Duration::from_secs(1)
        } else {
            self.list
        };
        self.input + self.term + KILL_LIMIT + list
    }

    /// What is left of it when it begins `late`.
    fn less(self, late: Duration) -> Self {
        let input = self.input.saturating_sub(late);
        let late = late.saturating_sub(self.input);
        let term = self.term.saturating_sub(late);
        let late = late.saturating_sub(self.term);
        let list = self.list.saturating_sub(late);
        Self { input, term, list }
    }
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
    /// soon as `grace` says. Answers what could not be ended. Takes at most
    /// [`Grace::whole`]. Without effect once it was reaped.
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

    /// [`Self::end_tree`] while it is held.
    #[cfg(unix)]
    fn end_held(&self, grace: Grace, ask: impl FnOnce()) -> Vec<u32> {
        end_held(
            super::looks::system(),
            self.pid,
            &self.ending.tree,
            grace,
            |_| ask(),
        )
    }

    /// Kills it and its own group without a look at the processes.
    #[cfg(unix)]
    fn kill_unlisted(&self) {
        // Under this lock it is not reaped; it is never held for long.
        let _child = lock(&self.child);
        if self.pid != 0 && !self.ending.reaped.load(Ordering::SeqCst) {
            kill_unlisted(self.pid);
        }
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
    let terminals = crate::agent_terminals::running_in(&root);
    std::thread::spawn(move || {
        let _host = host;
        std::thread::scope(|s| {
            for t in &terminals {
                s.spawn(|| t.end(Grace::STOP));
            }
            for h in agents.iter().flatten() {
                s.spawn(|| h.end_because(CLOSED, Grace::STOP));
            }
        });
    })
}

/// Ends every agent of this process, side by side, and lets none start any more. Returns at the
/// latest after [`Grace::whole`], whatever an agent does.
pub fn end_all_agents(grace: Grace) {
    // Before the lists are read: a start that is in none yet sees this.
    super::starting::quit();
    let hosts: Vec<_> = lock(&HOSTS)
        .iter()
        .filter_map(|(_, w)| w.upgrade())
        .collect();
    let begun = Instant::now();
    let until = begun + grace.whole();
    let (done, ended) = mpsc::channel::<()>();
    let terminals: Vec<_> = crate::agent_terminals::running()
        .into_iter()
        .map(std::sync::Arc::new)
        .collect();
    for t in &terminals {
        let (t, done) = (t.clone(), done.clone());
        std::thread::spawn(move || {
            // On a busy computer a thread begins late.
            t.end(grace.less(begun.elapsed()));
            let _ = done.send(());
        });
    }
    let agents: Vec<_> = hosts
        .iter()
        .flat_map(|h: &std::sync::Arc<AgentHost>| lock(&h.agents).clone())
        .collect();
    for h in &agents {
        let (h, done) = (h.clone(), done.clone());
        std::thread::spawn(move || {
            h.end_because(QUIT, grace.less(begun.elapsed()));
            let _ = done.send(());
        });
    }
    drop(done);
    // Ends early once every thread has let go of its sender.
    let late = loop {
        match ended.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(()) => {}
            Err(e) => break e == mpsc::RecvTimeoutError::Timeout,
        }
    };
    #[cfg(unix)]
    if late {
        // A thread that had no turn in time has killed nobody, and the program goes now.
        agents.iter().for_each(|h| h.kill_unlisted());
        terminals.iter().for_each(|t| t.kill_unlisted());
    }
    #[cfg(not(unix))]
    let _ = late;
    super::starting::wait_for_unlisted(until);
    // The program goes now: a host that went here would take its time for its agents once more.
    std::mem::forget(hosts);
}

/// Ends the child `pid` of this process and what it started, as [`Hosted::end_tree`] does; `ask` gets
/// what was found. It is not reaped meanwhile: its owner holds it. The times count from the call and
/// hold however long one of the `lists` takes, which are the system's but for tests.
#[cfg(unix)]
pub(super) fn end_held(
    lists: &std::sync::Arc<Lists>,
    pid: u32,
    tree: &Mutex<Option<super::tree::Tree>>,
    grace: Grace,
    ask: impl FnOnce(Option<&Seen>),
) -> Vec<u32> {
    use nix::sys::signal::Signal;
    let leads = super::tree::leads(pid);
    let begun = Instant::now();
    // At the latest; earlier when the list comes in time.
    let term = begun + grace.input + grace.list;
    let kill = term + grace.term;
    // Who ends all agents waits no longer than the whole; the last signal has to be sent before.
    let last = begun + grace.whole() - SPARE;
    let mut looks = Looks::new(lists, tree, pid);
    // Before it is asked: what it started is found only while it is still there. Asked without that
    // it ends, and whatever left its group is lost sight of. So the list gets all the time there is
    // before the first signal has to be sent.
    let mut new = looks.next(if grace == Grace::NONE { last } else { term });
    ask(new.as_ref());
    let mut seen = None;
    for (limit, end, signal) in [
        (grace.input, term, None),
        (grace.term, kill, Some(Signal::SIGTERM)),
        (KILL_LIMIT, last, Some(Signal::SIGKILL)),
    ] {
        let now = Instant::now();
        let until = end.min(now + limit);
        if now >= until && signal != Some(Signal::SIGKILL) {
            continue;
        }
        // What was listed just before is as good as a new list, which may not come in time any more.
        if new.is_none() {
            new = seen.take_if(|s: &mut Seen| s.asked.elapsed() <= LIST_LIMIT);
        }
        // Never listed: it is not waited for again.
        let mut unlisted_at = signal.map(|_| match (&new, &seen) {
            (None, None) => now,
            _ => until.min(now + LIST_LIMIT),
        });
        let mut sent = Vec::new();
        let mut once_more = signal == Some(Signal::SIGKILL);
        loop {
            if let Some(found) = new.take() {
                if let Some(signal) = signal {
                    unlisted_at = None;
                    for pid in &found.running {
                        // SIGKILL again for what was started since; SIGTERM once each.
                        if signal == Signal::SIGKILL || !sent.contains(pid) {
                            found.signal(*pid, signal);
                            sent.push(*pid);
                        }
                    }
                }
                if found.running.is_empty() {
                    return Vec::new();
                }
                // Only the agent sees that its input ended; once it is gone the rest is asked.
                if signal.is_none() && !found.running.contains(&pid) {
                    new = Some(found);
                    break;
                }
                seen = Some(found);
            }
            let now = Instant::now();
            // Nothing listed in time: the agent itself is not reaped, so its numbers are its own.
            if let Some(signal) = signal
                && unlisted_at.take_if(|at| now >= *at).is_some()
            {
                super::tree::signal_unlisted(pid, leads, signal);
            }
            let wait = if now < until {
                until
            } else if std::mem::take(&mut once_more) && looks.under_way() {
                // This list may show more to kill.
                last
            } else {
                break;
            };
            new = looks.next(unlisted_at.map_or(wait, |at| at.min(wait)));
        }
    }
    seen.map_or_else(Vec::new, |s| s.still_there())
}

/// Ends the program `pid` that leads a terminal and what it started (`SPEC-0393` behaviour 38): the
/// signal of a closed terminal comes first, then as for an agent. The caller holds it, so that it is
/// not reaped meanwhile. Answers what could not be ended.
#[cfg(unix)]
pub(crate) fn end_terminal(pid: u32, grace: Grace) -> Vec<u32> {
    use nix::sys::signal::Signal;
    end_held(
        super::looks::system(),
        pid,
        &Mutex::new(None),
        grace,
        |found| {
            if let Some(found) = found {
                for pid in &found.running {
                    found.signal(*pid, Signal::SIGHUP);
                }
            }
        },
    )
}

/// Kills the child `pid` of this process, which is not reaped meanwhile, and its own group.
#[cfg(unix)]
pub(crate) fn kill_unlisted(pid: u32) {
    super::tree::signal_unlisted(
        pid,
        super::tree::leads(pid),
        nix::sys::signal::Signal::SIGKILL,
    );
}
