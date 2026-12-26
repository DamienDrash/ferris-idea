//! The merge-conflict event source of the scheduler (`SPEC-0342` v5 behaviour 28): local Git
//! only, no network. It reports a `merge_conflict` event when the workspace's working tree gets
//! unmerged paths, and when the current branch stops merging cleanly with its upstream, each
//! once per new set of conflicted files.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{Event, EventKind, EventSource};

/// Where Git looks for hooks: nowhere.
const NO_HOOKS: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// Conflicted paths named in an event's data; the rest are counted.
pub const CONFLICT_PATHS_SHOWN: usize = 20;

/// A source of `merge_conflict` events for the Git working tree of a workspace (behaviour 28).
#[derive(Debug, Clone)]
pub struct MergeConflictSource {
    root: PathBuf,
    /// The conflicts of the last poll: subject and conflicted paths; `None` before the first.
    seen: Option<Vec<(String, Vec<String>)>>,
}

/// Runs `git` in `dir` with fixed arguments: no shell, no terminal prompt, no hooks, no file
/// system monitor, no external diff. Answers the exit code and standard output; `None` when Git
/// cannot be started.
fn git(dir: &Path, args: &[&str]) -> Option<(i32, String)> {
    let out = Command::new("git")
        .arg("-c")
        .arg(format!("core.hooksPath={NO_HOOKS}"))
        .args(["-c", "core.fsmonitor=false"])
        .arg("-C")
        .arg(crate::verbatim::for_program(dir))
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    Some((
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    ))
}

fn ok(dir: &Path, args: &[&str]) -> Option<String> {
    git(dir, args).and_then(|(code, out)| (code == 0).then_some(out))
}

/// NUL-separated names, sorted and without duplicates.
fn names(text: &str) -> Vec<String> {
    let mut v: Vec<String> = text
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    v.sort();
    v.dedup();
    v
}

impl MergeConflictSource {
    /// A source for the workspace `root`; its first poll takes the baseline.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            seen: None,
        }
    }

    /// The conflicts now: of the working tree, and of the branch with its upstream.
    fn conflicts(&self) -> Vec<(String, Vec<String>)> {
        let dir = &self.root;
        // Comparing files and merging start the filters and merge drivers the repository names
        // (`SPEC-0278` v6 behaviour 5b).
        if !crate::trust::allows_project_code(dir) {
            return Vec::new();
        }
        if ok(dir, &["rev-parse", "--is-inside-work-tree"]).is_none() {
            return Vec::new();
        }
        let branch = ok(dir, &["symbolic-ref", "--short", "-q", "HEAD"])
            .map(|b| b.trim().to_owned())
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| "HEAD".to_owned());
        let mut out = Vec::new();
        let unmerged = ok(
            dir,
            &[
                "diff",
                "--name-only",
                "--diff-filter=U",
                "--no-ext-diff",
                "-z",
            ],
        )
        .map(|o| names(&o))
        .unwrap_or_default();
        if !unmerged.is_empty() {
            out.push((branch.clone(), unmerged));
        }
        let upstream = ok(
            dir,
            &[
                "rev-parse",
                "--abbrev-ref",
                "--symbolic-full-name",
                "@{upstream}",
            ],
        )
        .map(|u| u.trim().to_owned())
        .filter(|u| !u.is_empty());
        if let Some(upstream) = upstream {
            // Exit code 1: the merge has conflicts; the paths follow the tree id (Git 2.38+).
            if let Some((1, text)) = git(
                dir,
                &[
                    "merge-tree",
                    "--write-tree",
                    "--name-only",
                    "--no-messages",
                    "-z",
                    "HEAD",
                    "@{upstream}",
                ],
            ) {
                let mut paths = names(&text);
                // The first name is the tree id the merge would have.
                if let Some(first) = text.split('\0').next() {
                    paths.retain(|p| p != first);
                }
                if !paths.is_empty() {
                    out.push((format!("{branch} with {upstream}"), paths));
                }
            }
        }
        out
    }
}

impl EventSource for MergeConflictSource {
    fn poll(&mut self) -> Vec<Event> {
        let now = self.conflicts();
        let Some(before) = self.seen.replace(now.clone()) else {
            return Vec::new();
        };
        now.into_iter()
            .filter(|c| !before.contains(c))
            .map(|(subject, paths)| {
                let shown = paths
                    .iter()
                    .take(CONFLICT_PATHS_SHOWN)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ");
                let more = paths.len().saturating_sub(CONFLICT_PATHS_SHOWN);
                let data = if more > 0 {
                    format!("conflicted: {shown} and {more} more")
                } else {
                    format!("conflicted: {shown}")
                };
                Event {
                    kind: EventKind::MergeConflict,
                    subject,
                    data,
                }
            })
            .collect()
    }
}
