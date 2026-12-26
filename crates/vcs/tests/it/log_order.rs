//! `SPEC-0086` v13 AK-35: in the log a commit's children stand before it, whatever the clocks say.
//! The histories are written with `git fast-import`, which sets every time.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use ferris_idea_vcs::{CommitInfo, Repo};

use crate::scratch::isolated;

/// `(branch, mark, time, parent marks)`; a branch points at its last commit.
fn import(dir: &Path, commits: &[(&str, usize, i64, &[usize])]) -> Repo {
    let mut stream = String::new();
    for (branch, mark, time, parents) in commits {
        write!(
            stream,
            "commit refs/heads/{branch}\nmark :{mark}\ncommitter T <t@example.invalid> {time} +0000\ndata <<E\nc{mark}\nE\n"
        )
        .unwrap();
        for (i, p) in parents.iter().enumerate() {
            writeln!(stream, "{} :{p}", if i == 0 { "from" } else { "merge" }).unwrap();
        }
        stream.push('\n');
    }
    let mut child = Command::new("git")
        .args(["fast-import", "--quiet"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    Repo::discover(dir).unwrap()
}

fn subjects(log: &[CommitInfo]) -> Vec<&str> {
    log.iter().map(|c| c.summary.as_str()).collect()
}

fn assert_children_first(log: &[CommitInfo]) {
    let place: HashMap<&str, usize> = log
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.as_str(), i))
        .collect();
    for c in log {
        for parent in &c.parents {
            if let Some(at) = place.get(parent.as_str()) {
                assert!(place[c.id.as_str()] < *at, "{} stands below", c.summary);
            }
        }
    }
}

#[test]
fn ak35_lines_of_one_second_stay_whole() {
    isolated(
        module_path!(),
        "ak35_lines_of_one_second_stay_whole",
        |dir| {
            let repo = import(
                dir,
                &[
                    ("main", 1, 50, &[]),
                    ("agent-a", 2, 50, &[1]),
                    ("agent-b", 3, 50, &[1]),
                    ("agent-a", 4, 50, &[2]),
                    ("agent-b", 5, 50, &[3]),
                    ("main", 6, 50, &[1]),
                    ("main", 7, 50, &[6, 4]),
                ],
            );
            let log = repo.log_all(100).unwrap();
            assert_eq!(log.len(), 7);
            assert_children_first(&log);
            // The line of agent-b is not mixed with another one.
            let names = subjects(&log);
            let at = names.iter().position(|n| *n == "c5").unwrap();
            assert_eq!(names[at + 1], "c3");
            assert_eq!(names[0], "c7");
        },
    );
}

#[test]
fn ak35_times_that_run_backwards() {
    isolated(module_path!(), "ak35_times_that_run_backwards", |dir| {
        let repo = import(
            dir,
            &[
                ("main", 1, 900, &[]),
                ("main", 2, 800, &[1]),
                ("side", 3, 100, &[2]),
                ("main", 4, 700, &[2]),
                ("side", 5, 50, &[3]),
                ("main", 6, 600, &[4]),
            ],
        );
        let log = repo.log_all(100).unwrap();
        assert_eq!(log.len(), 6);
        assert_children_first(&log);
        let head = repo.log(100).unwrap();
        assert_eq!(subjects(&head), ["c6", "c4", "c2", "c1"]);
        // A shorter page is the beginning of the longer one.
        for n in 1..6 {
            assert_eq!(
                subjects(&repo.log_all(n).unwrap()),
                subjects(&log)[..n].to_vec()
            );
        }
    });
}

#[test]
fn ak35_a_branch_with_a_stopped_clock_stands_above_its_parent_in_a_long_history() {
    isolated(
        module_path!(),
        "ak35_a_branch_with_a_stopped_clock_stands_above_its_parent_in_a_long_history",
        |dir| {
            let parents: Vec<[usize; 1]> = (0..4_000).map(|n| [n]).collect();
            let mut commits: Vec<(&str, usize, i64, &[usize])> = (1..4_000_usize)
                .map(|n| {
                    let parents: &[usize] = if n == 1 { &[] } else { &parents[n - 1] };
                    ("main", n, 1_000_000 + n as i64 * 60, parents)
                })
                .collect();
            commits.push(("late", 5_000, 1, &parents[3_998]));
            let repo = import(dir, &commits);
            let log = repo.log_all(5).unwrap();
            assert_eq!(
                subjects(&log),
                ["c3999", "c5000", "c3998", "c3997", "c3996"]
            );
            assert!(repo.log_all(0).unwrap().is_empty());
        },
    );
}
