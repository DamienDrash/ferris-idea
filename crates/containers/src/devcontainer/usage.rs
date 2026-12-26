//! Whose processor time a workspace uses (`SPEC-0386` behaviour 69): people's programs are told apart
//! from what the engine started, by their parents and never by a name or by what the backend says.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::{DockerHost, ExecOptions};

/// Prints the line of every process with nothing but the shell itself.
pub(crate) const LIST_SCRIPT: &str = r#"for f in /proc/[0-9]*/stat; do read -r l < "$f" && printf '%s\n' "$l"; done 2>/dev/null; exit 0"#;
/// A user no program of a person runs as, so none can touch the look.
const NOBODY: &str = "65534:65534";
/// How long a sandbox may take to answer.
const ANSWER: Duration = Duration::from_secs(20);
/// Every process with its parent and its time, which holds that of its ended children.
const COLUMNS: &str = "ps_args=-eo%20pid,ppid,bsdtime%20--cumulative";

/// One process; times are milliseconds since it started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Process {
    /// 0 for what the engine started: its parent is outside the container.
    parent: u32,
    /// `None` when only the sum is known.
    own: Option<u64>,
    /// With its children that ended and were waited for.
    all: u64,
}

type List = BTreeMap<u32, Process>;

/// One look at a workspace's processor time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usage {
    /// The whole container's, by the engine's figures, in milliseconds.
    whole: u64,
    /// `None` when the engine's host cannot list processes.
    processes: Option<List>,
}

/// Looks at container `id`; `None` when it gives no figure now.
pub fn look(host: &DockerHost, id: &str, gvisor: bool) -> Option<Usage> {
    // The list first: what works between the two is then in the whole, not beyond it.
    let processes = if gvisor {
        Some(inside(host, id)?)
    } else {
        outside(host, id)
    };
    Some(Usage {
        whole: processor_ms(host, id)?,
        processes,
    })
}

/// The processor time in milliseconds that container `id` used so far, whoever used it, by the engine's
/// figures; `None` when it gives none now. For a container whose first process is what works in it.
pub fn processor_ms(host: &DockerHost, id: &str) -> Option<u64> {
    let v = host.json(&format!(
        "/containers/{id}/stats?stream=false&one-shot=true"
    ));
    let used = v.ok()?["cpu_stats"]["cpu_usage"]["total_usage"].as_u64()?;
    Some(used / 1_000_000)
}

/// The processes by gVisor's own kernel; its host sees only the sandbox.
fn inside(host: &DockerHost, id: &str) -> Option<List> {
    let command = ["/bin/sh", "-c", LIST_SCRIPT].map(str::to_owned);
    let clean = ["PATH=/usr/bin:/bin", "LD_PRELOAD=", "LD_LIBRARY_PATH="];
    let options = ExecOptions {
        workdir: Some("/".into()),
        env: clean.map(str::to_owned).to_vec(),
        user: Some(NOBODY.into()),
    };
    let out = host.exec(id, &command, &options, ANSWER).ok()?;
    let list: List = out.output.lines().filter_map(stat).collect();
    // Without the first process it is no list.
    (out.exit_code == Some(0) && list.contains_key(&1)).then_some(list)
}

/// A line of `/proc/<pid>/stat`; times are in ticks of 10 ms. A name may hold anything.
fn stat(line: &str) -> Option<(u32, Process)> {
    let (pid, rest) = line.split_once(" (")?;
    let fields: Vec<&str> = rest.rsplit_once(") ")?.1.split(' ').collect();
    // The state is field 3 of the line and the first one here.
    let ms = |n: usize| Some(fields.get(n - 3)?.parse::<u64>().ok()?.saturating_mul(10));
    let own = ms(14)?.saturating_add(ms(15)?);
    let process = Process {
        parent: fields.get(1)?.parse().ok()?,
        own: Some(own),
        all: own.saturating_add(ms(16)?).saturating_add(ms(17)?),
    };
    Some((pid.parse().ok()?, process))
}

/// The processes as the engine's host lists them.
fn outside(host: &DockerHost, id: &str) -> Option<List> {
    let v = host.json(&format!("/containers/{id}/top?{COLUMNS}")).ok()?;
    let mut list = List::new();
    for row in v["Processes"].as_array()? {
        let field = |n: usize| row[n].as_str().map(str::trim);
        let (minutes, seconds) = field(2)?.split_once(':')?;
        let minutes: u64 = minutes.parse().ok()?;
        let seconds = minutes
            .saturating_mul(60)
            .saturating_add(seconds.parse().ok()?);
        let process = Process {
            parent: field(1)?.parse().ok()?,
            own: None,
            all: seconds.saturating_mul(1000),
        };
        list.insert(field(0)?.parse().ok()?, process);
    }
    // The parent of what the engine started is a process of the host.
    let known: Vec<u32> = list.keys().copied().collect();
    for p in list.values_mut() {
        if known.binary_search(&p.parent).is_err() {
            p.parent = 0;
        }
    }
    (!list.is_empty()).then_some(list)
}

impl Usage {
    /// The processor time in milliseconds that people's programs used since `before`.
    pub fn work_since(&self, before: &Self) -> u64 {
        let whole = self.whole.saturating_sub(before.whole);
        let (Some(was), Some(is)) = (&before.processes, &self.processes) else {
            return whole;
        };
        let ours = |l: &List, pid: u32| l.get(&pid).is_some_and(|p| p.parent == 0);
        let sum = |l: &List| {
            let people = l.values().filter(|p| p.parent != 0);
            people.fold(0, |n: u64, p| n.saturating_add(p.all))
        };
        // The time of a program that ended went to its parent. Where that is one of ours it left the
        // sum, which must not hide what the others did.
        let left = was
            .iter()
            .filter(|(pid, p)| ours(was, p.parent) && !is.contains_key(pid));
        let left = left.fold(0, |n: u64, (_, p)| n.saturating_add(p.all));
        let people = sum(is).saturating_add(left).saturating_sub(sum(was));
        let own = is.iter().filter(|(_, p)| p.parent == 0);
        let own = own.fold(0, |n: u64, (pid, p)| {
            let then = was.get(pid).and_then(|p| p.own).unwrap_or(0);
            n.saturating_add(p.own.unwrap_or(0).saturating_sub(then))
        });
        // gVisor counts a tick that was only touched as a whole one: no more than their share of what
        // was really used.
        let counted = u128::from(people) + u128::from(own);
        let share = (u128::from(whole) * u128::from(people)).checked_div(counted);
        share.map_or(0, |s| {
            u64::try_from(s).map_or(people, |share| people.min(share))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `(pid, parent, own, with children)`; the first process is always there.
    fn usage(whole: u64, processes: &[(u32, u32, u64, u64)]) -> Usage {
        let of = |&(pid, parent, own, all): &(u32, u32, u64, u64)| {
            let own = Some(own);
            (pid, Process { parent, own, all })
        };
        let list = [(1, 0, 0, 0)].iter().chain(processes).map(of).collect();
        Usage {
            whole,
            processes: Some(list),
        }
    }

    const BACKEND: u32 = 11;
    const SHELL: u32 = 20;

    #[test]
    fn the_backend_alone_is_no_work_however_slow_the_machine() {
        let before = usage(
            9_000,
            &[(BACKEND, 0, 5_000, 8_000), (SHELL, BACKEND, 30, 40)],
        );
        for ours in [300, 3_200, 7_000, 60_000] {
            // It also waited for a program of its own, and a new way in was opened.
            let now = [
                (BACKEND, 0, 5_000 + ours, 9_000 + ours),
                (SHELL, BACKEND, 40, 50),
                (30, 0, 500, 500),
            ];
            let now = usage(9_500 + ours, &now);
            assert!(now.work_since(&before) <= 10, "{ours}");
        }
    }

    #[test]
    fn a_build_of_short_programs_counts_beside_a_busy_backend() {
        let before = usage(0, &[(BACKEND, 0, 0, 0), (SHELL, BACKEND, 0, 0)]);
        let make = [
            (BACKEND, 0, 300, 300),
            (SHELL, BACKEND, 0, 0),
            (21, SHELL, 10, 1_300),
        ];
        assert_eq!(usage(1_600, &make).work_since(&before), 1_300);
        // Its parent ended, so it is a child of the first process; it stays a person's.
        let orphan = [(BACKEND, 0, 300, 300), (21, 1, 1_300, 1_300)];
        assert_eq!(usage(1_600, &orphan).work_since(&before), 1_300);
    }

    #[test]
    fn a_program_that_ends_hides_no_other_and_counts_nothing_twice() {
        let busy = |all| (22, SHELL, all, all);
        let shell = |all| (SHELL, BACKEND, 0, all);
        let a = usage(
            90_000,
            &[
                (BACKEND, 0, 0, 0),
                shell(0),
                busy(100),
                (30, BACKEND, 80_000, 80_000),
            ],
        );
        // A run of 80 s ended and its time went to the backend; the other one used 2 s.
        let b = [(BACKEND, 0, 0, 80_000), shell(0), busy(2_100)];
        let b = usage(92_000, &b);
        assert_eq!(b.work_since(&a), 2_000);
        // That one ended too: its shell has its time, and nobody did anything.
        let c = usage(92_100, &[(BACKEND, 0, 0, 80_000), shell(2_100)]);
        assert_eq!(c.work_since(&b), 0);
    }

    #[test]
    fn ticks_and_forged_lists_are_worth_no_more_than_the_processor_time_used() {
        let before = usage(0, &[(BACKEND, 0, 0, 0), (SHELL, BACKEND, 0, 0)]);
        // Measured: 450 wakes are counted as 1 s and cost 0.36 s.
        let ticks = [
            (BACKEND, 0, 300, 300),
            (SHELL, BACKEND, 0, 0),
            (21, SHELL, 1_000, 1_000),
        ];
        assert!(usage(560, &ticks).work_since(&before) < 500);
        let forged = [(SHELL, BACKEND, u64::MAX, u64::MAX), (22, 1, 5, u64::MAX)];
        assert!(usage(700, &forged).work_since(&before) <= 700);
        assert_eq!(before.work_since(&before), 0);
    }

    #[test]
    fn a_name_moves_no_field() {
        let line = "14 (a) R 0 (b) S 8 383 2 0 0 0 9 9 9 9 120 5 1 2 20 0 1 0 832444 1 2";
        let process = Process {
            parent: 8,
            own: Some(1_250),
            all: 1_280,
        };
        assert_eq!(stat(line), Some((14, process)));
        for broken in ["14 (a", "b) R 1 2 3", "", "x (sh) S 1 1", "7 (sh) S 1 1 1"] {
            assert_eq!(stat(broken), None, "{broken}");
        }
    }
}
