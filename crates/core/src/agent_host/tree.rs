//! Which processes are an agent's (`SPEC-0393` behaviour 11): the agent, its own process group,
//! what is found below it, and the groups those lead, also after a parent between them ended.
//!
//! A process number alone says nothing: the system gives it to another program once its process
//! is gone. So a process counts as the agent's only while its number **and** its start time are the
//! ones seen, and it is looked at again right before each signal. A process group counts only while
//! a process known to be the agent's is in it (the system does not reuse the number until the
//! group is empty) or while the agent itself has not been reaped. Only single processes are
//! signalled, or, when the system does not list them, the agent's own group; never the group of
//! this program, and nothing is guessed: a process that left the
//! agent's groups and whose parents have all ended is not found any more.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use nix::sys::signal::{Signal, kill, killpg};
use nix::unistd::{Pid, getpgid, getpgrp};

/// The system's `ps`.
const PS: &str = "/bin/ps";

/// One process of the user as `ps` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Row {
    parent: u32,
    pub(super) group: u32,
    /// Ended, not yet reaped by its parent.
    ended: bool,
    /// The start time as `ps` words it.
    start: String,
}

/// The processes of a moment by number.
pub(super) type Table = HashMap<u32, Row>;

/// The user's processes now; `None` when the system does not list them within `limit`.
pub(super) fn table(limit: Duration) -> Option<Table> {
    let mut ps = Command::new(PS)
        .args(["-A", "-o", "pid=,ppid=,pgid=,uid=,stat=,lstart="])
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = ps.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = Vec::new();
        let whole = out.read_to_end(&mut text).is_ok();
        let _ = tx.send(whole.then_some(text));
    });
    let text = rx.recv_timeout(limit).ok().flatten();
    if text.is_none() {
        let _ = ps.kill();
    }
    let listed = ps.wait().is_ok_and(|s| s.success());
    let text = text.filter(|_| listed)?;
    Some(parse(
        &String::from_utf8_lossy(&text),
        nix::unistd::getuid().as_raw(),
    ))
}

/// The rows of the user `uid` in the lines of [`table`]'s `ps`.
fn parse(text: &str, uid: u32) -> Table {
    text.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let pid = w.next()?.parse().ok()?;
            let parent = w.next()?.parse().ok()?;
            let group = w.next()?.parse().ok()?;
            let owner: u32 = w.next()?.parse().ok()?;
            let ended = w.next()?.starts_with('Z');
            let start = w.collect::<Vec<_>>().join(" ");
            (owner == uid && !start.is_empty()).then_some((
                pid,
                Row {
                    parent,
                    group,
                    ended,
                    start,
                },
            ))
        })
        .collect()
}

/// The processes of one agent, as far as they were seen.
#[derive(Debug)]
pub(super) struct Tree {
    /// This program's process number and group.
    me: (u32, u32),
    leader: u32,
    /// Number and start time of every process seen as the agent's.
    known: HashMap<u32, String>,
    /// The process groups led by one of them.
    groups: HashSet<u32>,
}

impl Tree {
    /// The tree of the agent process `leader`, a child of this program.
    pub(super) fn of(leader: u32) -> Self {
        Self::seen_by(
            (
                std::process::id(),
                u32::try_from(getpgrp().as_raw()).unwrap_or(0),
            ),
            leader,
        )
    }

    fn seen_by(me: (u32, u32), leader: u32) -> Self {
        Self {
            me,
            leader,
            known: HashMap::new(),
            groups: HashSet::new(),
        }
    }

    /// Takes in what `now` shows and answers the agent's processes that still run. `held` says
    /// that the agent itself is not reaped, so that its number still means it.
    pub(super) fn look(&mut self, now: &Table, held: bool) -> Vec<u32> {
        // A number with another start time belongs to somebody else now. One that is missing stays
        // known: of two who look at once, one may have an older list.
        self.known
            .retain(|pid, start| now.get(pid).is_none_or(|r| r.start == *start));
        if held
            && let Some(r) = now.get(&self.leader)
            && r.parent == self.me.0
        {
            self.known.insert(self.leader, r.start.clone());
        }
        loop {
            // A group is the agent's while one of its processes is in it.
            let known = &self.known;
            self.groups.extend(
                known
                    .keys()
                    .filter(|p| now.get(p).is_some_and(|r| r.group == **p)),
            );
            let ours: HashSet<u32> = known
                .keys()
                .filter_map(|p| now.get(p))
                .map(|r| r.group)
                .filter(|g| self.groups.contains(g))
                .collect();
            let more: Vec<(u32, String)> = now
                .iter()
                .filter(|(pid, r)| {
                    !known.contains_key(pid)
                        && self.mine(**pid)
                        // A missing parent may be another user's process with that number by now.
                        && (known.contains_key(&r.parent) && now.contains_key(&r.parent)
                            || ours.contains(&r.group))
                })
                .map(|(pid, r)| (*pid, r.start.clone()))
                .collect();
            if more.is_empty() {
                break;
            }
            self.known.extend(more);
        }
        let mut running: Vec<u32> = self
            .known
            .keys()
            .copied()
            .filter(|p| self.mine(*p) && now.get(p).is_some_and(|r| !r.ended))
            .collect();
        running.sort_unstable();
        running
    }

    /// Whether the agent itself was in any list yet.
    pub(super) fn saw_its_agent(&self) -> bool {
        self.known.contains_key(&self.leader)
    }

    /// Whether `pid` may be an agent's at all: never the system's first processes nor this program.
    fn mine(&self, pid: u32) -> bool {
        pid > 1 && pid != self.me.0 && pid != self.me.1
    }
}

/// Sends `signal` to the single process `pid` that [`Tree::look`] just answered for `now`. A list may
/// have taken a while: the process gets nothing once its group is another than in that list.
pub(super) fn signal(pid: u32, now: &Table, signal: Signal) {
    if still_there(pid, now)
        && let Ok(pid) = i32::try_from(pid)
    {
        let _ = kill(Pid::from_raw(pid), signal);
    }
}

/// Whether the running process `leader` leads a group that is not this program's.
pub(super) fn leads(leader: u32) -> bool {
    i32::try_from(leader)
        .is_ok_and(|p| p > 1 && getpgid(Some(Pid::from_raw(p))) == Ok(Pid::from_raw(p)))
        && getpgrp() != Pid::from_raw(leader.cast_signed())
}

/// Sends `signal` to the agent `leader` without a list of the processes: to its group when it `leads`
/// one of its own, which the system does not say any more once it has ended, and to itself. Only
/// while it is not reaped, so that both numbers are its own.
pub(super) fn signal_unlisted(leader: u32, leads: bool, signal: Signal) {
    let Some(pid) = i32::try_from(leader).ok().filter(|p| *p > 1) else {
        return;
    };
    let pid = Pid::from_raw(pid);
    if leads {
        let _ = killpg(pid, signal);
    }
    let _ = kill(pid, signal);
}

/// Whether the process `pid` of the list `seen` still runs in the same group, without a new list.
pub(super) fn still_there(pid: u32, seen: &Table) -> bool {
    let Some(group) = seen.get(&pid).map(|r| r.group) else {
        return false;
    };
    let of = i32::try_from(pid).ok().filter(|p| *p > 1);
    // Linux answers for an ended process that is not reaped yet as well.
    #[cfg(target_os = "linux")]
    let of = of.filter(|p| {
        std::fs::read_to_string(format!("/proc/{p}/stat")).is_ok_and(|s| !s.contains(") Z "))
    });
    of.and_then(|p| getpgid(Some(Pid::from_raw(p))).ok())
        .is_some_and(|g| u32::try_from(g.as_raw()) == Ok(group))
}

/// What a list shows now of the processes in `seen`, made without the system's `ps`, so that a test
/// says itself how long a list takes. This program's own children are not reaped meanwhile.
#[cfg(test)]
pub(super) fn still(seen: &Table) -> Table {
    let runs = |pid: &u32| still_there(*pid, seen);
    seen.iter()
        .filter(|(pid, r)| runs(pid) || r.parent == std::process::id())
        .map(|(pid, r)| {
            let mut r = r.clone();
            r.ended = !runs(pid);
            if !runs(&r.parent) {
                r.parent = 1;
            }
            (*pid, r)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: (u32, u32) = (100, 90);

    /// `pid parent group start`, a start beginning with `Z` being an ended process.
    fn rows(list: &[(u32, u32, u32, &str)]) -> Table {
        list.iter()
            .map(|(pid, parent, group, start)| {
                let row = Row {
                    parent: *parent,
                    group: *group,
                    ended: start.starts_with('Z'),
                    start: start.trim_start_matches('Z').to_owned(),
                };
                (*pid, row)
            })
            .collect()
    }

    /// This program (100 in the group 90 of its shell), another program of that group, a stranger.
    const OTHERS: [(u32, u32, u32, &str); 4] = [
        (90, 1, 90, "a"),
        (100, 90, 90, "b"),
        (101, 100, 90, "c"),
        (500, 1, 500, "d"),
    ];

    fn with(list: &[(u32, u32, u32, &str)]) -> Table {
        rows(&[&OTHERS[..], list].concat())
    }

    #[test]
    fn the_lines_of_ps_are_read_for_the_user_only() {
        let t = parse(
            "    1     0     1     0 Ss   Tue Dec 29 04:00:00 2026\n\
             \x20 200   100   200   501 S+   Tue Dec 29 05:00:00 2026\n\
             \x20 201   200   200   501 Z    Tue Dec 29 05:00:01 2026\n\
             damaged\n",
            501,
        );
        assert_eq!(t.len(), 2);
        assert_eq!((t[&200].parent, t[&200].group), (100, 200));
        assert_eq!(t[&200].start, "Tue Dec 29 05:00:00 2026");
        assert!(t[&201].ended && !t[&200].ended);
    }

    /// The agent's group, what left it and what that started, also when a parent has ended.
    #[test]
    fn the_whole_tree_is_the_agents() {
        let mut t = Tree::seen_by(ME, 200);
        let now = with(&[
            (200, 100, 200, "e"),
            (201, 200, 200, "f"),
            // Left the group; its child has a group of its own again.
            (202, 200, 202, "g"),
            (203, 202, 203, "h"),
            // Its parent ended, but it is still in the agent's group.
            (204, 1, 200, "i"),
        ]);
        assert_eq!(t.look(&now, true), [200, 201, 202, 203, 204]);
        // The agent and 202 are gone; what they left is known, and a process that joined a
        // group of theirs since is found.
        let now = with(&[
            (203, 1, 203, "h"),
            (204, 1, 200, "i"),
            (205, 1, 200, "j"),
            (206, 1, 203, "k"),
        ]);
        assert_eq!(t.look(&now, false), [203, 204, 205, 206]);
    }

    /// AK-4: neither a number nor a group that means somebody else by now is ever answered.
    #[test]
    fn a_reused_number_or_group_is_not_the_agents() {
        let mut t = Tree::seen_by(ME, 200);
        assert_eq!(
            t.look(&with(&[(200, 100, 200, "e"), (201, 200, 200, "f")]), true),
            [200, 201]
        );
        // Everything ended, and the system gave both numbers and the group to another program.
        let now = with(&[(200, 1, 200, "x"), (201, 200, 200, "y")]);
        assert_eq!(t.look(&now, false), Vec::<u32>::new());
        // Also when the new program is by chance a child of this one, but the agent was reaped.
        let now = with(&[(200, 100, 200, "x")]);
        assert_eq!(t.look(&now, false), Vec::<u32>::new());
        // A tree that never saw its agent answers nothing for a stranger with that number.
        let mut t = Tree::seen_by(ME, 500);
        assert_eq!(t.look(&with(&[]), true), Vec::<u32>::new());
    }

    /// Of two lists under way at once the older may come last: nothing is forgotten by it.
    #[test]
    fn an_older_list_loses_nothing() {
        let mut t = Tree::seen_by(ME, 200);
        let older = with(&[(200, 100, 200, "e")]);
        let newer = with(&[(200, 100, 200, "e"), (201, 200, 201, "f")]);
        assert_eq!(t.look(&newer, true), [200, 201]);
        assert_eq!(t.look(&older, true), [200]);
        assert_eq!(t.look(&with(&[(201, 1, 201, "f")]), true), [201]);
        // The number of 200 may be another user's by now, who is in no list: its child is not ours.
        assert_eq!(
            t.look(&with(&[(201, 1, 201, "f"), (300, 200, 300, "g")]), true),
            [201]
        );
        // Its number under another start time is somebody else's.
        assert_eq!(
            t.look(&with(&[(201, 1, 201, "x")]), true),
            Vec::<u32>::new()
        );
    }

    /// AK-4: an agent in the group of this program (a server in a terminal) takes neither that
    /// group nor this program with it.
    #[test]
    fn the_group_of_this_program_is_never_taken() {
        let mut t = Tree::seen_by(ME, 200);
        let now = with(&[(200, 100, 90, "e"), (201, 200, 90, "f")]);
        assert_eq!(t.look(&now, true), [200, 201]);
        // An ended agent, not yet reaped, is no process to signal; its child still is.
        let now = with(&[(200, 100, 90, "Ze"), (201, 200, 90, "f")]);
        assert_eq!(t.look(&now, true), [201]);
    }
}
