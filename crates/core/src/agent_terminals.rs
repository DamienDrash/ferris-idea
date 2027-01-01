//! Agents that Ferris IDEA started in a terminal (`SPEC-0393` behaviours 33 to 41), with a window and
//! without. What they say comes from [`crate::terminal_agents`]; here is their process: ending it as a
//! whole, and holding the terminal while its project has no window.
//!
//! Toolkit-free and without the terminal itself: whoever has the terminal gives its [`Program`],
//! and hands the terminal over, unread here, when its window closes. Nothing is typed into one
//! that is held.

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use crate::agent_host::{self, AgentState, ending::Grace};
use crate::terminal_agents::{Registry, SessionSnapshot, TerminalGuard};

/// How often the clock looks at every agent here: the person's stop reaches them within it.
const LOOK: Duration = Duration::from_millis(400);
/// How many looks one after the other must find the shell itself in front: between two programs it is
/// in front for a moment.
const SHELL_LOOKS: u8 = 3;
/// Why it ended, in its session.
const CLOSED: &str = "The project's window was closed; this session was stopped.";
const STOPPED: &str = "Stopped by you, with everything it had started.";
const ENDED: &str = "Claude Code ended while this project had no window.";
const AI_OFF: &str = "AI features were switched off; this session was stopped.";

/// The program that leads a terminal: a shell with the agent in front of it.
pub trait Program: Send + Sync {
    /// Its process number.
    fn pid(&self) -> Option<u32>;
    /// Keeps it from being reaped until what is answered is dropped; `None` once it was reaped.
    fn hold(&self) -> Option<Box<dyn Any + Send + Sync>>;
    /// Whether another program than the shell is in front of the terminal.
    fn runs_in_front(&self) -> bool;
}

struct Entry {
    root: PathBuf,
    id: String,
    sessions: Arc<Registry>,
    program: Arc<dyn Program>,
}

impl Entry {
    fn snapshot(&self) -> Option<SessionSnapshot> {
        self.sessions.snapshot(&self.id).filter(|s| !s.ended)
    }
}

/// The agents whose terminal has a process, each as long as its [`TerminalAgent`] lives.
static RUNNING: Mutex<Vec<Weak<Entry>>> = Mutex::new(Vec::new());
/// Whether the clock runs. Changed under the lock of [`RUNNING`].
static CLOCK: Mutex<bool> = Mutex::new(false);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The agent of one terminal, kept with that terminal: it goes with it.
pub struct TerminalAgent {
    root: PathBuf,
    id: String,
    sessions: Arc<Registry>,
    _guard: TerminalGuard,
    entry: Option<Arc<Entry>>,
}

impl TerminalAgent {
    /// The session `id` of `sessions`, whose terminal has not started yet.
    pub fn new(sessions: Arc<Registry>, id: String, guard: TerminalGuard) -> Self {
        Self {
            root: sessions.root().to_path_buf(),
            id,
            sessions,
            _guard: guard,
            entry: None,
        }
    }

    /// Its session's id.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Whether its terminal still has a program to look after.
    pub fn runs(&self) -> bool {
        self.entry.is_some()
    }

    /// Its terminal started `program`: from now on it can be ended as a whole.
    pub fn started(&mut self, program: Arc<dyn Program>) {
        let entry = Arc::new(Entry {
            root: self.root.clone(),
            id: self.id.clone(),
            sessions: self.sessions.clone(),
            program,
        });
        let mut all = lock(&RUNNING);
        all.push(Arc::downgrade(&entry));
        self.entry = Some(entry);
        let mut clock = lock(&CLOCK);
        if !*clock {
            *clock = std::thread::Builder::new()
                .name("agent-terminals".into())
                .spawn(run_clock)
                .is_ok();
        }
    }

    /// Whether it may go on without a window (behaviour 34): its session has not ended and it is in
    /// front of its shell.
    fn goes_on(&self) -> bool {
        self.entry
            .as_ref()
            .is_some_and(|e| e.snapshot().is_some() && e.program.runs_in_front())
    }
}

/// One that is being ended. It is held from the moment it was listed, so its number means it.
pub(crate) struct Ending {
    entry: Arc<Entry>,
    hold: Option<Box<dyn Any + Send + Sync>>,
}

impl Ending {
    fn of(entry: Arc<Entry>) -> Self {
        let hold = entry.program.hold();
        Self { entry, hold }
    }

    /// Kills its shell and that one's own group without a look at the processes.
    #[cfg(unix)]
    pub(crate) fn kill_unlisted(&self) {
        if let (Some(_), Some(pid)) = (&self.hold, self.entry.program.pid()) {
            agent_host::ending::kill_unlisted(pid);
        }
    }

    /// Ends its shell, the agent and what they started. Answers what could not be ended.
    pub(crate) fn end(&self, grace: Grace) -> Vec<u32> {
        let (Some(_), Some(pid)) = (&self.hold, self.entry.program.pid()) else {
            return Vec::new();
        };
        #[cfg(unix)]
        return agent_host::ending::end_terminal(pid, grace);
        // The terminal ends its own process there; no agent goes on without a window.
        #[cfg(not(unix))]
        {
            let _ = (pid, grace);
            Vec::new()
        }
    }
}

/// Every agent in a terminal of this process, held for ending it.
pub(crate) fn running() -> Vec<Ending> {
    entries().into_iter().map(Ending::of).collect()
}

/// Those of the project at the canonical `root`.
pub(crate) fn running_in(root: &Path) -> Vec<Ending> {
    let of = entries().into_iter().filter(|e| e.root == root);
    of.map(Ending::of).collect()
}

fn entries() -> Vec<Arc<Entry>> {
    let mut all = lock(&RUNNING);
    all.retain(|e| e.strong_count() > 0);
    all.iter().filter_map(Weak::upgrade).collect()
}

fn find(root: &Path, id: &str) -> Option<Arc<Entry>> {
    let root = canon(root);
    entries().into_iter().find(|e| e.root == root && e.id == id)
}

fn canon(root: &Path) -> PathBuf {
    std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
}

/// Whether `id` is an agent in a terminal here that can be stopped.
pub fn runs(root: &Path, id: &str) -> bool {
    find(root, id).is_some_and(|e| e.snapshot().is_some())
}

/// Stop (behaviour 38): ends the agent `id` of the project at `root` with its terminal's shell and
/// what they started. Takes up to three seconds and a little more: not for the window's thread.
pub fn stop(root: &Path, id: &str) -> Result<(), String> {
    let entry = find(root, id).ok_or("it has ended already")?;
    end_now(entry, STOPPED)
}

fn end_now(entry: Arc<Entry>, why: &str) -> Result<(), String> {
    let left = Ending::of(entry.clone()).end(Grace::STOP);
    if left.is_empty() {
        entry.sessions.end_session(&entry.id, why);
        return Ok(());
    }
    let numbers: Vec<String> = left.iter().map(ToString::to_string).collect();
    Err(format!(
        "could not be ended and may still run: process {}",
        numbers.join(", ")
    ))
}

/// A terminal with an agent, as its window hands it over and gets it back.
pub struct Terminal {
    /// Its agent.
    pub agent: TerminalAgent,
    /// The terminal, as the window has it.
    pub terminal: Box<dyn Any + Send>,
}

struct Held {
    root: PathBuf,
    terminal: Terminal,
    /// Looks in a row that found the shell itself in front.
    shell: u8,
    /// It is being ended.
    ending: bool,
}

static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());

/// The window of the project at `root` closes with these `terminals`. Those whose agent may go on are
/// held if `keep` says so, all others end with what they started; that is not waited for.
pub fn window_closed(root: &Path, terminals: Vec<Terminal>, keep: bool) {
    let root = canon(root);
    for terminal in terminals {
        if cfg!(unix) && keep && terminal.agent.goes_on() {
            lock(&HELD).push(Held {
                root: root.clone(),
                terminal,
                shell: 0,
                ending: false,
            });
            continue;
        }
        let Some(entry) = terminal.agent.entry.clone() else {
            continue;
        };
        // Listed and held before the window goes.
        let ending = Ending::of(entry);
        std::thread::spawn(move || {
            ending.end(Grace::STOP);
            let agent = &terminal.agent;
            agent.sessions.end_session(&agent.id, CLOSED);
        });
    }
}

/// The project at `root` has a window again: its terminals, those that ended meanwhile too.
pub fn window_opened(root: &Path) -> Vec<Terminal> {
    let root = canon(root);
    let mut held = lock(&HELD);
    let (back, rest) = std::mem::take(&mut *held)
        .into_iter()
        .partition(|h| h.root == root);
    *held = rest;
    drop(held);
    let back: Vec<Held> = back;
    back.into_iter()
        .map(|mut h| {
            // One that ended, or is being ended just now, comes back as its last screen only; who ends
            // it goes on with that.
            let entry = h.terminal.agent.entry.as_ref();
            if h.ending || entry.is_some_and(|e| e.snapshot().is_none()) {
                h.terminal.agent.entry = None;
            }
            h.terminal
        })
        .collect()
}

/// The agents in held terminals of the project at the canonical `root` that still run.
pub(crate) fn held_in(root: &Path) -> Vec<(String, AgentState)> {
    let entries: Vec<Arc<Entry>> = lock(&HELD)
        .iter()
        .filter(|h| h.root == root)
        .filter_map(|h| h.terminal.agent.entry.clone())
        .collect();
    entries
        .iter()
        .filter_map(|e| Some((e.id.clone(), e.snapshot()?.state)))
        .collect()
}

/// AI features were switched off (behaviour 41): those without a window end.
pub(crate) fn ai_features_off() {
    let held: Vec<_> = lock(&HELD)
        .iter()
        .filter_map(|h| h.terminal.agent.entry.clone())
        .collect();
    for entry in held {
        std::thread::spawn(move || end_now(entry, AI_OFF));
    }
}

fn run_clock() {
    loop {
        std::thread::sleep(LOOK);
        {
            let mut all = lock(&RUNNING);
            all.retain(|e| e.strong_count() > 0);
            if all.is_empty() {
                *lock(&CLOCK) = false;
                return;
            }
        }
        for entry in entries() {
            look(&entry);
        }
    }
}

/// One look: the person's stop for every agent in a terminal, and for one without a window its own
/// end and the person's cap of running time.
fn look(entry: &Arc<Entry>) {
    if entry.snapshot().is_none() && !is_held(entry) {
        // The person's shell, in their window.
        return;
    }
    let why = agent_host::terminal_stop(&entry.root).or_else(|| without_window(entry));
    let Some(why) = why else { return };
    if let Some(h) = lock(&HELD).iter_mut().find(|h| is(h, entry)) {
        if h.ending {
            return;
        }
        h.ending = true;
    }
    let entry = entry.clone();
    std::thread::spawn(move || {
        if let Err(left) = end_now(entry.clone(), &why) {
            // Named in its session; it counts as running, and the next look tries again.
            entry.sessions.say(&entry.id, &left);
        }
        let mut held = lock(&HELD);
        if let Some(h) = held.iter_mut().find(|h| is(h, &entry)) {
            h.ending = false;
            if entry.snapshot().is_none() {
                // Its last screen stays; nothing is left to end.
                h.terminal.agent.entry = None;
            }
        }
    });
}

fn is(held: &Held, entry: &Arc<Entry>) -> bool {
    let own = held.terminal.agent.entry.as_ref();
    own.is_some_and(|e| Arc::ptr_eq(e, entry))
}

fn is_held(entry: &Arc<Entry>) -> bool {
    lock(&HELD).iter().any(|h| is(h, entry))
}

/// Why an agent without a window ends now, if it does.
fn without_window(entry: &Arc<Entry>) -> Option<String> {
    if !is_held(entry) {
        return None;
    }
    // No window reads its events; no change waits for review without one.
    entry.sessions.poll(0);
    let front = entry.program.runs_in_front();
    let looks = {
        let mut held = lock(&HELD);
        let h = held.iter_mut().find(|h| is(h, entry))?;
        h.shell = if front { 0 } else { h.shell.saturating_add(1) };
        h.shell
    };
    if entry.snapshot().is_none() || looks >= SHELL_LOOKS {
        return Some(ENDED.into());
    }
    agent_host::terminal_over(&entry.root, entry.sessions.age(&entry.id)?)
}
