//! What a task changed, whether it was checked and what it cost (`SPEC-0392` behaviours 8 to 10),
//! from what is recorded.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{Known, SAFE_MODE, Trust};
use crate::agent_turns::TurnChanges;
use crate::agent_worktree::{self, queue::Queue};
use crate::session_history::{Event, Line};

/// What a task changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// Files.
    pub files: usize,
    /// Lines added.
    pub added: u64,
    /// Lines removed.
    pub removed: u64,
    /// Files whose lines are in neither number: new to Git, not text, or past the limit.
    pub without_lines: usize,
    /// Commits; none in the project folder, where they are not told apart.
    pub commits: Option<usize>,
    /// Only turns from this one on are recorded.
    pub since_turn: Option<u64>,
    /// The project has more files than were compared, so there may be more changes.
    pub incomplete: bool,
}

impl Changes {
    /// Of an own working copy, Git's numbers.
    pub fn of_copy(c: &agent_worktree::Changes) -> Self {
        let lines = |f: fn(&agent_worktree::FileChange) -> Option<u64>| {
            c.files.iter().filter_map(f).sum::<u64>()
        };
        Self {
            files: c.files.len() + c.untracked.len() + c.truncated,
            added: lines(|f| f.added),
            removed: lines(|f| f.removed),
            without_lines: c.files.iter().filter(|f| f.added.is_none()).count()
                + c.untracked.len()
                + c.truncated,
            commits: Some(c.commits),
            since_turn: None,
            incomplete: false,
        }
    }

    /// In the project folder: the sum of the turns' recorded changes, without turns that were
    /// undone. `ended` turns have ended; the host keeps the newest records only.
    pub fn of_turns(ended: u64, turns: &[TurnChanges]) -> Known<Self> {
        let Some(first) = turns.iter().map(|t| t.turn).min() else {
            return if ended == 0 {
                Known::Is(Self::default())
            } else {
                Known::Not("The changes of its turns are not recorded".into())
            };
        };
        let mut out = Self {
            since_turn: (first > 1).then_some(first),
            incomplete: turns.iter().any(|t| t.truncated),
            ..Self::default()
        };
        let mut files = BTreeSet::new();
        let mut binary = BTreeSet::new();
        for f in turns.iter().filter(|t| !t.undone).flat_map(|t| &t.files) {
            files.insert(&f.path);
            if f.binary {
                binary.insert(&f.path);
            }
            out.added += f.added as u64;
            out.removed += f.removed as u64;
        }
        out.files = files.len();
        out.without_lines = binary.len();
        Known::Is(out)
    }
}

/// What a working copy holds, as far as it is compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyState {
    /// The commit checked out.
    pub commit: String,
    /// Files changed against it, new ones included.
    pub changed: usize,
}

impl CopyState {
    /// Whether `now` differs; none when both have changed files, since their contents are not
    /// compared.
    fn differs(&self, now: &Self) -> Option<bool> {
        if self.commit != now.commit || (self.changed == 0) != (now.changed == 0) {
            Some(true)
        } else {
            (self.changed == 0).then_some(false)
        }
    }
}

/// What Git says of a working copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyLook {
    /// What it changed since it was made.
    pub changes: Known<Changes>,
    /// What it holds, to compare a check run with.
    pub state: Known<CopyState>,
}

/// Asks Git for the working copy at `dir`, made from commit `base`. In a project that is not
/// trusted no Git runs (behaviour 3). Starts programs: only in the background.
pub fn read_copy(trust: Trust, dir: &Path, base: Option<&str>) -> CopyLook {
    if trust != Trust::Trusted || !crate::trust::allows_project_code(dir) {
        return CopyLook {
            changes: Known::Not(SAFE_MODE.into()),
            state: Known::Not(SAFE_MODE.into()),
        };
    }
    // Git's own words can name folders and are not shown.
    let failed = || "Git could not tell".to_owned();
    let since = |commit: &str| agent_worktree::changes_since(dir, commit).map_err(|_| failed());
    let changes = match base {
        Some(base) => since(base).map(|c| Changes::of_copy(&c)),
        None => Err("The commit it was made from is not known".into()),
    };
    CopyLook {
        changes: changes.map_or_else(Known::Not, Known::Is),
        state: read_state(trust, dir),
    }
}

/// Only what the working copy at `dir` holds, as [`read_copy`] does.
pub fn read_state(trust: Trust, dir: &Path) -> Known<CopyState> {
    if trust != Trust::Trusted || !crate::trust::allows_project_code(dir) {
        return Known::Not(SAFE_MODE.into());
    }
    let state = agent_worktree::head(dir).and_then(|commit| {
        let changed = Changes::of_copy(&agent_worktree::changes_since(dir, &commit)?).files;
        Ok(CopyState { commit, changed })
    });
    state.map_or_else(|_| Known::Not("Git could not tell".into()), Known::Is)
}

/// A recorded check run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// When (Unix seconds).
    pub at: u64,
    /// The gate that did not pass.
    pub failed: Option<String>,
    /// What the working copy held, when that was recorded.
    pub copy: Option<CopyState>,
}

impl Run {
    /// The newest test of agent worktree `name` in the merge queue, which tests its branch's
    /// commit.
    pub fn of_queue(queue: &Queue, name: &str) -> Option<Self> {
        let test = queue
            .entries
            .iter()
            .filter(|e| e.name == name)
            .filter_map(|e| e.test.as_ref())
            .max_by_key(|t| t.at)?;
        let gate = |status: &str| test.gates.iter().find(|g| g.status == status);
        Some(Self {
            at: test.at,
            failed: (!test.passed).then(|| {
                gate("failed")
                    .or_else(|| gate("not_run"))
                    .map_or_else(|| "a gate".to_owned(), |g| g.name.clone())
            }),
            copy: Some(CopyState {
                commit: test.tip.clone(),
                changed: 0,
            }),
        })
    }

    /// The newest run of the check gates in a session's history, oldest line first. The gates of
    /// one run stand together there, each once.
    pub fn of_history(lines: &[Line]) -> Option<Self> {
        let mut run: Option<Self> = None;
        let mut names = BTreeSet::new();
        for l in lines.iter().rev() {
            match &l.event {
                Event::CheckGate { gate, passed, .. } => {
                    if !names.insert(gate) {
                        break;
                    }
                    let run = run.get_or_insert(Self {
                        at: l.time / 1000,
                        failed: None,
                        copy: None,
                    });
                    if !passed {
                        run.failed = Some(gate.clone());
                    }
                }
                _ if run.is_some() => break,
                _ => {}
            }
        }
        run
    }
}

/// What the newest recorded run says of the working copy now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checks {
    /// None is recorded.
    NotRun,
    /// It passed.
    Passed {
        /// When.
        at: u64,
    },
    /// It failed.
    Failed {
        /// When.
        at: u64,
        /// At this gate.
        gate: String,
    },
    /// The working copy changed since.
    OutOfDate {
        /// When it ran.
        at: u64,
        /// Whether it had passed.
        passed: bool,
    },
}

impl Checks {
    /// `run` against what the working copy holds now (behaviour 9). A result that cannot be
    /// compared is never given as one that holds.
    pub fn of(run: Option<&Run>, now: &Known<CopyState>) -> Known<Self> {
        let Some(run) = run else {
            return Known::Is(Checks::NotRun);
        };
        let word = if run.failed.is_some() {
            "failed"
        } else {
            "passed"
        };
        let now = match now {
            Known::Is(now) => now,
            Known::Not(why) => return Known::Not(why.clone()),
        };
        match run.copy.as_ref().and_then(|c| c.differs(now)) {
            None => Known::Not(format!(
                "A check {word}; whether the files changed since is not known"
            )),
            Some(true) => Known::Is(Checks::OutOfDate {
                at: run.at,
                passed: run.failed.is_none(),
            }),
            Some(false) => Known::Is(match &run.failed {
                Some(gate) => Checks::Failed {
                    at: run.at,
                    gate: gate.clone(),
                },
                None => Checks::Passed { at: run.at },
            }),
        }
    }
}

/// How an amount is meant.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Money {
    /// The currency.
    pub currency: String,
    /// The agent's own estimate.
    pub estimated: bool,
    /// Part of a plan, not billed.
    pub not_billed: bool,
}

/// What a task cost (behaviour 10): one amount for each currency and meaning, never added up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cost {
    /// Millionths of the currency.
    pub amounts: BTreeMap<Money, u64>,
    /// Turns whose cost, or a part of it, is not known.
    pub unknown_turns: u64,
    /// In a sum: tasks of which nothing is known.
    pub unknown_tasks: u64,
}

impl Cost {
    /// From a session's events, oldest first.
    pub fn of<'a>(events: impl IntoIterator<Item = &'a Event>) -> Self {
        let mut out = Self::default();
        // A turn's cost lines follow it; several without a price are one unknown turn.
        let mut counted = false;
        for e in events {
            match e {
                Event::Turn { cost_unknown, .. } => {
                    counted = *cost_unknown;
                    out.unknown_turns += u64::from(*cost_unknown);
                }
                Event::Cost {
                    cost_micros: Some(micros),
                    currency: Some(currency),
                    estimate,
                    billed,
                    ..
                } => out.put(
                    Money {
                        currency: currency.clone(),
                        estimated: *estimate,
                        not_billed: *billed == Some(false),
                    },
                    *micros,
                ),
                Event::Cost { .. } if !counted => {
                    counted = true;
                    out.unknown_turns += 1;
                }
                _ => {}
            }
        }
        out
    }

    fn put(&mut self, money: Money, micros: u64) {
        let sum = self.amounts.entry(money).or_default();
        *sum = sum.saturating_add(micros);
    }

    /// Adds another task's cost, each currency and meaning to its own.
    pub fn add(&mut self, other: &Self) {
        for (money, micros) in &other.amounts {
            self.put(money.clone(), *micros);
        }
        self.unknown_turns += other.unknown_turns;
        self.unknown_tasks += other.unknown_tasks;
    }

    /// The amounts and what is not known, each named: "1.20 EUR", "≈ 0.42 USD, not billed",
    /// "2 turns of unknown cost". Empty when nothing was recorded.
    pub fn words(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .amounts
            .iter()
            .map(|(m, micros)| {
                let amount = if (1..10_000).contains(micros) {
                    "< 0.01".to_owned()
                } else {
                    let cents = micros / 10_000 + u64::from(micros % 10_000 >= 5_000);
                    format!("{}.{:02}", cents / 100, cents % 100)
                };
                format!(
                    "{}{amount} {}{}",
                    if m.estimated { "≈ " } else { "" },
                    m.currency,
                    if m.not_billed { ", not billed" } else { "" }
                )
            })
            .collect();
        for (n, what) in [(self.unknown_turns, "turn"), (self.unknown_tasks, "task")] {
            match n {
                0 => {}
                1 => out.push(format!("1 {what} of unknown cost")),
                n => out.push(format!("{n} {what}s of unknown cost")),
            }
        }
        out
    }
}
