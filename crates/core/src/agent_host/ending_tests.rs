//! `SPEC-0393` AK-4 on a computer so busy that the list of the processes comes late or not at all:
//! the agent and what it started end all the same, in time. The programs are real; how long a list
//! takes is the test's.

use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::ending::{Grace, end_held};
use super::looks::Lists;
use super::tree::{Table, still, still_there, table};

/// A program in the agent's group, one that ignores SIGTERM there and one with a group of its own.
#[cfg(not(target_os = "linux"))]
const PROGRAMS: &str = "/bin/sleep 306 & a=$!; (trap '' TERM; exec /bin/sleep 307) & b=$!
set -m; /bin/sleep 308 & c=$!; set +m; echo $$ $a $b $c";
/// Without a terminal the shell of Linux gives no job a group of its own; `setsid` does.
#[cfg(target_os = "linux")]
const PROGRAMS: &str = "/bin/sleep 306 & a=$!; (trap '' TERM; exec /bin/sleep 307) & b=$!
setsid /bin/sleep 308 & c=$!; echo $$ $a $b $c";

struct Agent {
    child: Child,
    /// Itself and its programs; the last one has a group of its own.
    pids: Vec<u32>,
    /// The list of the processes with all of them in it.
    seen: Arc<Table>,
}

impl Agent {
    /// One that ends with its input, or one that ignores that and SIGTERM.
    fn start(stubborn: bool) -> Self {
        let script = if stubborn {
            format!("trap '' TERM; {PROGRAMS}\nwhile :; do /bin/sleep 1; done")
        } else {
            format!("{PROGRAMS}\nread line")
        };
        let mut child = Command::new("/bin/sh")
            .args(["-c", &script])
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let pids: Vec<u32> = line
            .split_whitespace()
            .map(|p| p.parse().unwrap())
            .collect();
        assert_eq!(pids.len(), 4, "{line}");
        // The last one may still be on its way into its own group.
        let until = Instant::now() + Duration::from_secs(60);
        let seen = loop {
            let now = table(Duration::from_secs(60)).expect("a list");
            if now.get(&pids[3]).is_some_and(|r| r.group == pids[3]) {
                break Arc::new(now);
            }
            assert!(Instant::now() < until, "no group of its own: {pids:?}");
        };
        let agent = Self { child, pids, seen };
        assert_eq!(agent.running(), agent.pids);
        agent
    }

    fn running(&self) -> Vec<u32> {
        let all = self.pids.iter().copied();
        all.filter(|p| still_there(*p, &self.seen)).collect()
    }

    /// Ends it with the lists of `list`, which gets how many came before and the time it has.
    /// Answers what was named and how long it took.
    fn end(
        &mut self,
        grace: Grace,
        list: impl Fn(usize, Duration, &Table) -> Option<Table> + Send + Sync + 'static,
    ) -> (Vec<u32>, Duration) {
        let (count, seen) = (AtomicUsize::new(0), self.seen.clone());
        let lists =
            Lists::new(move |limit| list(count.fetch_add(1, Ordering::SeqCst), limit, &seen));
        let begun = Instant::now();
        let stdin = self.child.stdin.take();
        let left = end_held(&lists, self.child.id(), &Mutex::new(None), grace, |_| {
            drop(stdin);
        });
        (left, begun.elapsed())
    }

    /// What still runs; a moment for the system to clear what was killed.
    fn left(&self) -> Vec<u32> {
        let until = Instant::now() + Duration::from_secs(2);
        while !self.running().is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        self.running()
    }
}

impl Drop for Agent {
    /// A failed test leaves nothing either: all are this test's own and were seen running.
    fn drop(&mut self) {
        for pid in self.running() {
            let _ = Command::new("/bin/kill")
                .args(["-KILL", &pid.to_string()])
                .status();
        }
        let _ = self.child.wait();
    }
}

/// A list that takes `time`; given less, it is given up as the system's is.
fn taking(time: Duration, limit: Duration, seen: &Table) -> Option<Table> {
    std::thread::sleep(time.min(limit));
    (time <= limit).then(|| still(seen))
}

#[test]
fn slow_lists_lose_nothing_of_the_agent() {
    for (grace, stubborn) in [
        (Grace::QUIT, false),
        (Grace::QUIT, true),
        (Grace::STOP, false),
        (Grace::STOP, true),
    ] {
        let mut agent = Agent::start(stubborn);
        let (named, took) = agent.end(grace, |_, limit, seen| {
            taking(Duration::from_millis(700), limit, seen)
        });
        assert_eq!(
            agent.left(),
            Vec::<u32>::new(),
            "{grace:?}, stubborn {stubborn}"
        );
        assert_eq!(named, Vec::<u32>::new());
        assert!(took < grace.whole(), "{took:?}");
    }
}

/// The second signal, and a host that goes: nobody is asked, and still nothing is lost.
#[test]
fn a_slow_list_loses_nothing_at_once_either() {
    let mut agent = Agent::start(true);
    agent.end(Grace::NONE, |_, limit, seen| {
        taking(Duration::from_millis(450), limit, seen)
    });
    assert_eq!(agent.left(), Vec::<u32>::new());
}

#[test]
fn a_list_that_fails_is_asked_for_again_before_the_agent_ends() {
    for grace in [Grace::QUIT, Grace::NONE] {
        let mut agent = Agent::start(false);
        agent.end(grace, |n, _, seen| (n > 0).then(|| still(seen)));
        assert_eq!(agent.left(), Vec::<u32>::new(), "{grace:?}");
    }
}

/// A system too busy even to start `ps` in time: the kill is sent before the program is gone.
#[test]
fn a_list_that_hangs_delays_no_kill() {
    for stubborn in [true, false] {
        let mut agent = Agent::start(stubborn);
        let begun = Instant::now();
        let (pids, seen) = (agent.pids.clone(), agent.seen.clone());
        let watch = std::thread::spawn(move || {
            while pids[..3].iter().any(|p| still_there(*p, &seen)) {
                if begun.elapsed() > Duration::from_secs(20) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            begun.elapsed()
        });
        agent.end(Grace::QUIT, |_, _, _| {
            std::thread::sleep(Duration::from_millis(900));
            None
        });
        let gone = watch.join().unwrap();
        assert!(gone < Grace::QUIT.whole(), "killed after {gone:?}");
        // Never listed, so nothing says that the one with a group of its own is the agent's.
        assert_eq!(agent.running(), agent.pids[3..]);
    }
}

/// Lists that stop just before the kill: what was listed a moment ago is killed all the same.
#[test]
fn what_was_listed_just_before_the_kill_is_killed() {
    let mut agent = Agent::start(true);
    let begun = Instant::now();
    agent.end(Grace::QUIT, move |_, _, seen| {
        if begun.elapsed() < Duration::from_millis(1600) {
            return Some(still(seen));
        }
        std::thread::sleep(Duration::from_secs(3));
        None
    });
    assert_eq!(agent.left(), Vec::<u32>::new());
}

/// What was seen once and could not be looked at again is not signalled, but named (behaviour 11).
#[test]
fn what_was_seen_and_not_seen_again_is_named() {
    let mut agent = Agent::start(true);
    let (named, took) = agent.end(Grace::QUIT, |n, _, seen| (n == 0).then(|| still(seen)));
    assert_eq!(named, agent.pids[3..]);
    assert_eq!(agent.running(), named);
    assert!(took < Grace::QUIT.whole(), "{took:?}");
}
