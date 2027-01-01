//! Looking for an agent's processes while it is being ended (`SPEC-0393` behaviours 11 and 14). On a
//! busy computer the system takes long to list them, so a list is made beside the endings: it is
//! given the time there is, all who wait get the same one, and each can act at its own time meanwhile.

use std::sync::{Arc, Condvar, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::lock;
use super::tree::{Table, Tree};

/// The pause between two lists.
const PAUSE: Duration = Duration::from_millis(100);
/// A list that takes longer is given up; nobody waits that long.
const GIVE_UP: Duration = Duration::from_secs(4);

/// The lists of the processes, one after the other for all who look. Who makes them is handed in, so
/// that a test can make slow and failing ones; the program itself only ever uses [`system`].
pub(super) struct Lists {
    /// Answers within the time it is given, else `None`.
    make: Box<dyn Fn(Duration) -> Option<Table> + Send + Sync>,
    state: Mutex<State>,
    /// A list came or failed.
    changed: Condvar,
}

struct State {
    /// When the newest list under way was asked for.
    making: Option<Instant>,
    /// How many have come.
    count: u64,
    /// The last one asked for of those, and when that was.
    newest: Option<Dated>,
    /// When the next one may be asked for.
    next: Instant,
}

/// A list and when it was asked for: it shows what ran then or later.
type Dated = (Instant, Arc<Table>);

/// The lists of the system.
pub(super) fn system() -> &'static Arc<Lists> {
    static SYSTEM: LazyLock<Arc<Lists>> = LazyLock::new(|| Lists::new(super::tree::table));
    &SYSTEM
}

impl Lists {
    pub(super) fn new(
        make: impl Fn(Duration) -> Option<Table> + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            make: Box::new(make),
            state: Mutex::new(State {
                making: None,
                count: 0,
                newest: None,
                next: Instant::now(),
            }),
            changed: Condvar::new(),
        })
    }

    /// The first list that comes after `seen` many did; `None` when there is none at `until`. One
    /// that failed is asked for again, and who needs one asked for since `need` gets none that is older
    /// without another being made.
    fn after(self: &Arc<Self>, seen: &mut u64, need: Instant, until: Instant) -> Option<Dated> {
        let mut state = lock(&self.state);
        loop {
            if state.count > *seen {
                *seen = state.count;
                if let Some(newest) = &state.newest {
                    return Some(newest.clone());
                }
            }
            let now = Instant::now();
            if now >= until {
                return None;
            }
            let wake = match state.making {
                Some(asked) if asked >= need => until,
                None if now < state.next => until.min(state.next),
                _ => {
                    state.making = Some(now);
                    // Without a thread it goes at once, as a list that failed; not under the lock.
                    drop(state);
                    let coming = Coming {
                        lists: self.clone(),
                        asked: now,
                        table: None,
                    };
                    let _ = std::thread::Builder::new()
                        .name("agent-processes".into())
                        .spawn(move || {
                            let mut coming = coming;
                            coming.table = (coming.lists.make)(GIVE_UP);
                        });
                    state = lock(&self.state);
                    continue;
                }
            };
            state = self
                .changed
                .wait_timeout(state, wake.saturating_duration_since(now))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

/// A list under way; who waits for it is told when this goes, whatever became of it.
struct Coming {
    lists: Arc<Lists>,
    asked: Instant,
    table: Option<Table>,
}

impl Drop for Coming {
    fn drop(&mut self) {
        let mut state = lock(&self.lists.state);
        if state.making == Some(self.asked) {
            state.making = None;
        }
        // Of two under way at once the older one may come last.
        if let Some(table) = self.table.take()
            && state.newest.as_ref().is_none_or(|n| n.0 < self.asked)
        {
            state.count += 1;
            state.newest = Some((self.asked, Arc::new(table)));
        }
        state.next = Instant::now() + PAUSE;
        self.lists.changed.notify_all();
    }
}

/// What one look found.
pub(super) struct Seen {
    /// When its list was asked for.
    pub(super) asked: Instant,
    table: Arc<Table>,
    /// The agent's processes that ran then.
    pub(super) running: Vec<u32>,
}

impl Seen {
    /// Sends `signal` to the process `pid` of this look.
    pub(super) fn signal(&self, pid: u32, signal: nix::sys::signal::Signal) {
        super::tree::signal(pid, &self.table, signal);
    }

    /// Those of its processes that are still there, as far as that can be said without a new list.
    pub(super) fn still_there(&self) -> Vec<u32> {
        let all = self.running.iter().copied();
        all.filter(|p| super::tree::still_there(*p, &self.table))
            .collect()
    }
}

/// The looks at the processes of one agent, one after the other.
pub(super) struct Looks<'a> {
    lists: &'a Arc<Lists>,
    tree: &'a Mutex<Option<Tree>>,
    leader: u32,
    seen: u64,
    begun: Instant,
    /// A list asked for by somebody else before: what was started since is not in it.
    older: Option<Seen>,
}

impl<'a> Looks<'a> {
    pub(super) fn new(lists: &'a Arc<Lists>, tree: &'a Mutex<Option<Tree>>, leader: u32) -> Self {
        let seen = lock(&lists.state).count;
        Self {
            lists,
            tree,
            leader,
            seen,
            begun: Instant::now(),
            older: None,
        }
    }

    /// Whether a list is being made.
    pub(super) fn under_way(&self) -> bool {
        lock(&self.lists.state).making.is_some()
    }

    /// What the next list shows; `None` when there is none at `until`. An older one that came
    /// meanwhile is answered only then.
    pub(super) fn next(&mut self, until: Instant) -> Option<Seen> {
        loop {
            let Some((asked, table)) = self.lists.after(&mut self.seen, self.begun, until) else {
                return self.older.take();
            };
            let mut tree = lock(self.tree);
            let tree = tree.get_or_insert_with(|| Tree::of(self.leader));
            let running = tree.look(&table, true);
            // One from before this agent was started says nothing about it.
            let found = tree.saw_its_agent().then_some(Seen {
                asked,
                table,
                running,
            });
            if asked >= self.begun {
                self.older = None;
                if found.is_some() {
                    return found;
                }
            } else {
                self.older = found;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// Who looks at the same time does not wait for a list of its own.
    #[test]
    fn all_who_wait_get_the_same_list() {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        let lists = Lists::new(|_| {
            let n = MADE.fetch_add(1, Ordering::SeqCst);
            // Until both wait for it.
            while ASKED.load(Ordering::SeqCst) < 2 {
                std::thread::yield_now();
            }
            (n > 0).then(Table::new)
        });
        let now = Instant::now();
        let wait = || {
            ASKED.fetch_add(1, Ordering::SeqCst);
            let list = lists.after(&mut 0, now, now + Duration::from_secs(60));
            list.expect("a list").1
        };
        let (a, b) = std::thread::scope(|s| {
            let a = s.spawn(wait);
            let b = s.spawn(wait);
            (a.join().unwrap(), b.join().unwrap())
        });
        // The first one failed, the second one came, and a third was never asked for.
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(MADE.load(Ordering::SeqCst), 2);
    }

    /// One asked for before says nothing about what was started since: another is made at once.
    #[test]
    fn an_older_list_is_not_taken_for_a_new_one() {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let (go, may_go) = std::sync::mpsc::channel::<()>();
        let may_go = Mutex::new(may_go);
        let lists = Lists::new(move |_| {
            if MADE.fetch_add(1, Ordering::SeqCst) == 0 {
                let _ = lock(&may_go).recv();
            }
            Some(Table::new())
        });
        let long = Duration::from_secs(60);
        let first = Instant::now();
        // Gives up at once; its list goes on.
        assert!(lists.after(&mut 0, first, first + PAUSE).is_none());
        let second = Instant::now();
        let mut seen = 0;
        let (asked, _) = lists.after(&mut seen, second, second + long).unwrap();
        assert!(asked >= second);
        // The older one comes last and is nobody's news.
        go.send(()).unwrap();
        let third = Instant::now();
        let (asked, _) = lists.after(&mut seen, third, third + long).unwrap();
        assert!(asked >= third);
    }
}
