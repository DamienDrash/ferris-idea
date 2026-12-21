//! The run state of the task graph (`SPEC-0359` v2 behaviours 19–27, ROADMAP M12.2): leases on
//! work items, attempts with their result and artefacts, retries with backoff up to a maximum, and
//! the `failed` result. It lives in the engine's local run log `runs.jsonl` beside the private
//! store, never in the items (ADR-0034 decision 1); the state is rebuilt by replaying the log, so a
//! crash loses nothing but a lease, which then runs out. Every change goes through one transition
//! table here, and every change of an item's state through [`Store::plan_update`] with its guards.

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Actor, ItemChange, Link, Loaded, Plan, State, Store, check_link, private_store_dir};

/// The run log's name in the private store folder.
pub const RUNS_FILE: &str = "runs.jsonl";
/// Shortest, default and longest lease, in seconds (behaviour 20).
pub const LEASE_MIN: u64 = 60;
/// See [`LEASE_MIN`].
pub const LEASE_DEFAULT: u64 = 900;
/// See [`LEASE_MIN`].
pub const LEASE_MAX: u64 = 3600;
/// Failed attempts after which the run is `failed` (behaviour 23).
pub const ATTEMPTS_MAX: u32 = 3;
/// The wait after the first failed attempt, doubled after each further one (behaviour 22).
pub const BACKOFF_BASE: u64 = 60;
/// The longest wait before a retry.
pub const BACKOFF_MAX: u64 = 3600;
/// Artefacts one attempt may name (behaviour 24).
pub const ARTEFACTS_MAX: usize = 20;
/// The longest reason of a result.
pub const REASON_MAX: usize = 500;

/// The run log of the workspace `root` (behaviour 19).
pub fn runs_file(grant_file: &Path, root: &Path) -> PathBuf {
    private_store_dir(grant_file, root).join(RUNS_FILE)
}

/// How an attempt ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The work is ready for review.
    Succeeded,
    /// The work did not succeed.
    Failed,
}

/// A change of the run state (behaviours 20–24).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Op {
    /// Takes the item for `lease` seconds and starts an attempt.
    Claim {
        /// Seconds the lease lasts.
        lease: u64,
    },
    /// Extends the holder's lease by `lease` seconds from now.
    Renew {
        /// Seconds the lease lasts.
        lease: u64,
    },
    /// Gives the item back; the attempt does not count as failed.
    Release,
    /// Ends the attempt with its result.
    End {
        /// The result.
        result: Outcome,
        /// Why, in the holder's words (untrusted data).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        /// What the attempt made: commits, branches, pull requests, change sets, test runs, files.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        artefacts: Vec<Link>,
    },
}

/// One line of the run log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// When, in seconds since 1970.
    pub at: u64,
    /// The item's id.
    pub item: String,
    /// Who.
    pub actor: Actor,
    /// The attempt, counted from 1.
    pub attempt: u32,
    /// Until when the lease runs, for a claim and a renewal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
    /// A claim after a person reopened a failed item: earlier failures no longer count.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fresh: bool,
    /// The change.
    #[serde(flatten)]
    pub op: Op,
}

/// The run state of one item at a moment (behaviour 25).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "run", rename_all = "snake_case")]
pub enum Run {
    /// Nobody works on it and it may be claimed.
    Idle,
    /// `holder` works on attempt `attempt` until `until`.
    Leased {
        /// Who holds the lease.
        holder: Actor,
        /// The attempt.
        attempt: u32,
        /// When the lease runs out.
        until: u64,
    },
    /// Attempt `failures` failed or ran out; the next may start at `not_before`.
    Waiting {
        /// Failed attempts counted.
        failures: u32,
        /// When a retry may start.
        not_before: u64,
    },
    /// The last attempt succeeded.
    Succeeded,
    /// [`ATTEMPTS_MAX`] attempts failed; a person decides.
    Failed {
        /// Failed attempts counted.
        failures: u32,
    },
}

/// One attempt as the log tells it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Attempt {
    /// The attempt, counted from 1.
    pub attempt: u32,
    /// Who claimed it.
    pub holder: Actor,
    /// When it was claimed.
    pub started: u64,
    /// `succeeded`, `failed`, `released`, `expired`, or `running`.
    pub result: &'static str,
    /// When it ended or ran out.
    pub ended: Option<u64>,
    /// The holder's reason.
    pub reason: Option<String>,
    /// What it made.
    pub artefacts: Vec<Link>,
}

/// The replayed runs of one item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct History {
    /// The run state now.
    pub run: Run,
    /// Every attempt, oldest first.
    pub attempts: Vec<Attempt>,
    /// Failed attempts that count toward [`ATTEMPTS_MAX`].
    pub failures: u32,
}

/// The wait before the retry after `failures` failed attempts (behaviour 22).
pub fn backoff(failures: u32) -> u64 {
    BACKOFF_BASE
        .saturating_mul(1u64 << failures.saturating_sub(1).min(16))
        .min(BACKOFF_MAX)
}

/// Replays the log lines of one item, in log order, as at `now` (behaviours 25, 26).
pub fn replay(lines: &[&Line], now: u64) -> History {
    let (mut attempts, mut failures, mut last_fail) = (Vec::<Attempt>::new(), 0u32, 0u64);
    let mut lease: Option<(usize, u64)> = None;
    // A lease that ran out before `at` is a failed attempt from its end (behaviour 26).
    let run_out = |attempts: &mut Vec<Attempt>,
                   lease: &mut Option<(usize, u64)>,
                   failures: &mut u32,
                   last_fail: &mut u64,
                   at: u64| {
        if let Some((i, until)) = *lease
            && until <= at
        {
            attempts[i].result = "expired";
            attempts[i].ended = Some(until);
            *failures += 1;
            *last_fail = until;
            *lease = None;
        }
    };
    for l in lines {
        run_out(
            &mut attempts,
            &mut lease,
            &mut failures,
            &mut last_fail,
            l.at,
        );
        match &l.op {
            Op::Claim { .. } => {
                if l.fresh {
                    failures = 0;
                }
                attempts.push(Attempt {
                    attempt: l.attempt,
                    holder: l.actor.clone(),
                    started: l.at,
                    result: "running",
                    ended: None,
                    reason: None,
                    artefacts: Vec::new(),
                });
                lease = Some((attempts.len() - 1, l.until.unwrap_or(l.at)));
            }
            Op::Renew { .. } => {
                if let Some((_, until)) = lease.as_mut() {
                    *until = l.until.unwrap_or(*until);
                }
            }
            Op::Release | Op::End { .. } => {
                if let Some((i, _)) = lease.take() {
                    let a = &mut attempts[i];
                    a.ended = Some(l.at);
                    a.result = match &l.op {
                        Op::End {
                            result,
                            reason,
                            artefacts,
                        } => {
                            a.reason.clone_from(reason);
                            a.artefacts.clone_from(artefacts);
                            if *result == Outcome::Failed {
                                failures += 1;
                                last_fail = l.at;
                                "failed"
                            } else {
                                "succeeded"
                            }
                        }
                        _ => "released",
                    };
                }
            }
        }
    }
    run_out(
        &mut attempts,
        &mut lease,
        &mut failures,
        &mut last_fail,
        now,
    );
    let run = if let Some((i, until)) = lease {
        Run::Leased {
            holder: attempts[i].holder.clone(),
            attempt: attempts[i].attempt,
            until,
        }
    } else if attempts.last().is_some_and(|a| a.result == "succeeded") {
        Run::Succeeded
    } else if failures >= ATTEMPTS_MAX {
        Run::Failed { failures }
    } else if failures > 0
        && attempts.last().is_some_and(|a| a.result != "released")
        && now < last_fail + backoff(failures)
    {
        Run::Waiting {
            failures,
            not_before: last_fail + backoff(failures),
        }
    } else {
        Run::Idle
    };
    History {
        run,
        attempts,
        failures,
    }
}

/// Reads the log: its lines in order, and a problem per line that is not one (behaviour 26).
pub fn parse(text: &str) -> (Vec<Line>, Vec<String>) {
    let (mut lines, mut problems) = (Vec::new(), Vec::new());
    for (n, l) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        match serde_json::from_str::<Line>(l) {
            Ok(line) => lines.push(line),
            Err(e) => problems.push(format!("{RUNS_FILE} line {}: {e}", n + 1)),
        }
    }
    (lines, problems)
}

/// The histories of every item in `lines` as at `now`.
pub fn histories(lines: &[Line], now: u64) -> BTreeMap<String, History> {
    let mut by: BTreeMap<&str, Vec<&Line>> = BTreeMap::new();
    for l in lines {
        by.entry(l.item.as_str()).or_default().push(l);
    }
    by.into_iter()
        .map(|(id, ls)| (id.to_owned(), replay(&ls, now)))
        .collect()
}

/// A change planned: the line to append, the item's change of state, and the run afterwards.
#[derive(Debug, Clone)]
pub struct Planned {
    /// The line.
    pub line: Line,
    /// The item's change, when its state moves (behaviour 21).
    pub item: Option<Plan>,
    /// The run state after the change.
    pub run: Run,
}

/// Checks `op` by `actor` on the item `key` against the transition table (behaviours 20–24) and
/// plans it with the item's change of state through the model's guards.
pub fn plan(
    store: &Store,
    loaded: &Loaded,
    lines: &[Line],
    key: &str,
    actor: &Actor,
    op: Op,
    now: u64,
) -> Result<Planned, String> {
    let t = loaded.resolve(key)?;
    let id = t.item.id.clone();
    let mine: Vec<&Line> = lines.iter().filter(|l| l.item == id).collect();
    let h = replay(&mine, now);
    let held = |what: &str| match &h.run {
        Run::Leased {
            holder, attempt, ..
        } if holder == actor => Ok(*attempt),
        Run::Leased { holder, until, .. } => Err(format!(
            "{} is leased by {holder} until {}; only the holder may {what}",
            t.key,
            super::rfc3339(*until)
        )),
        _ => Err(format!(
            "{actor} holds no lease on {}, so it cannot {what}",
            t.key
        )),
    };
    let lease_of = |lease: u64| {
        if (LEASE_MIN..=LEASE_MAX).contains(&lease) {
            Ok(now + lease)
        } else {
            Err(format!(
                "a lease lasts {LEASE_MIN} to {LEASE_MAX} seconds, not {lease}"
            ))
        }
    };
    let (attempt, until, fresh, to) = match &op {
        Op::Claim { lease } => {
            let until = lease_of(*lease)?;
            if let Some(a) = &t.item.assignee
                && a != actor
            {
                return Err(format!("{} is assigned to {a}", t.key));
            }
            let fresh = match &h.run {
                Run::Leased { holder, until, .. } => {
                    return Err(format!(
                        "{} is leased by {holder} until {}",
                        t.key,
                        super::rfc3339(*until)
                    ));
                }
                Run::Waiting {
                    failures,
                    not_before,
                } => {
                    return Err(format!(
                        "attempt {failures} of {} failed; the next may start at {}",
                        t.key,
                        super::rfc3339(*not_before)
                    ));
                }
                Run::Failed { failures } if t.item.state == State::Failed => {
                    return Err(format!(
                        "{} failed after {failures} attempts; a person reopens it first",
                        t.key
                    ));
                }
                Run::Failed { .. } => true,
                Run::Succeeded if matches!(t.item.state, State::InReview | State::Done) => {
                    return Err(format!("the last attempt on {} succeeded", t.key));
                }
                _ => false,
            };
            let n = h.attempts.last().map_or(0, |a| a.attempt) + 1;
            (n, Some(until), fresh, Some(State::InProgress))
        }
        Op::Renew { lease } => (held("renew it")?, Some(lease_of(*lease)?), false, None),
        Op::Release => (held("release it")?, None, false, Some(State::Ready)),
        Op::End {
            result,
            reason,
            artefacts,
        } => {
            let n = held("end its attempt")?;
            if reason
                .as_ref()
                .is_some_and(|r| r.chars().count() > REASON_MAX)
            {
                return Err(format!("a reason has at most {REASON_MAX} characters"));
            }
            if artefacts.len() > ARTEFACTS_MAX {
                return Err(format!(
                    "an attempt names at most {ARTEFACTS_MAX} artefacts"
                ));
            }
            artefacts.iter().try_for_each(check_link)?;
            let to = match result {
                Outcome::Succeeded => State::InReview,
                Outcome::Failed if h.failures + 1 >= ATTEMPTS_MAX => State::Failed,
                Outcome::Failed => State::Ready,
            };
            (n, None, false, Some(to))
        }
    };
    let item = match to {
        Some(s) if s != t.item.state => Some(store.plan_update(
            loaded,
            key,
            ItemChange {
                state: Some(s),
                ..Default::default()
            },
            actor,
            now,
        )?),
        _ => None,
    };
    let line = Line {
        at: now,
        item: id,
        actor: actor.clone(),
        attempt,
        until,
        fresh,
        op,
    };
    let mut after = mine;
    after.push(&line);
    let run = replay(&after, now).run;
    Ok(Planned { line, item, run })
}

/// Reads the run log at `file`; a missing log has no lines.
pub fn read(file: &Path) -> Result<(Vec<Line>, Vec<String>), String> {
    match std::fs::read_to_string(file) {
        Ok(text) => Ok(parse(&text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((Vec::new(), Vec::new())),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

/// Plans `op` again under the log's lock, writes the item's change through `write_item` and
/// appends the line, so two processes never both take one lease (behaviour 27).
pub fn apply(
    file: &Path,
    store: &Store,
    key: &str,
    actor: &Actor,
    op: Op,
    now: u64,
    write_item: impl FnOnce(&Plan) -> Result<(), String>,
) -> Result<Planned, String> {
    let io = |e: std::io::Error| format!("{}: {e}", file.display());
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let mut f = crate::private_fs::open(
        file,
        OpenOptions::new().read(true).append(true).create(true),
    )
    .map_err(io)?;
    // Held while the log is read, the item written and the line appended; freed when `f` closes.
    f.lock().map_err(io)?;
    let mut text = String::new();
    f.read_to_string(&mut text).map_err(io)?;
    let (lines, _) = parse(&text);
    let planned = plan(store, &store.load(), &lines, key, actor, op, now)?;
    if let Some(p) = &planned.item {
        write_item(p)?;
    }
    let mut out = serde_json::to_string(&planned.line).map_err(|e| e.to_string())?;
    out.push('\n');
    f.write_all(out.as_bytes())
        .and_then(|()| f.sync_all())
        .map_err(io)?;
    Ok(planned)
}
