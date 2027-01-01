//! The projects of this computer as the overview's model wants them (`SPEC-0392` behaviours 2 to
//! 10), gathered from what this process already holds and from its own records. Nothing is
//! started: only sessions that exist are read, and Git runs only in a trusted project.
//!
//! Everything here may read the disk or run Git: only in the background.

use std::path::Path;

use super::{
    Changes, Checks, CopyState, Cost, Facts, Known, Project, ProjectKey, Request, Run, Task, Trust,
    WorkingCopy, sources,
};
use crate::agent_host::{AgentHost, AgentSnapshot};
use crate::agent_worktree::{self, queue};
use crate::ai_sessions::{Kind, Registry, Say, Session};
use crate::session_history::{self as history, Line, SessionSummary};

/// The reason shown for what a session of the terminal does not tell.
const TERMINAL: &str = "Not recorded for a session in the terminal";
/// The reason shown where nothing is recorded.
const NO_HISTORY: &str = "The session history is off";
/// The most lines of a record read at once.
const PAGE: usize = 5_000;

/// What is known of a project beside its sessions.
#[derive(Debug)]
pub struct Place<'a> {
    /// Which one.
    pub key: ProjectKey,
    /// Its name.
    pub name: String,
    /// A window shows it.
    pub window: bool,
    /// It is in the person's portfolio.
    pub portfolio: bool,
    /// The folder of the session history, when known.
    pub history: Option<&'a Path>,
}

/// How much is read of each task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// Its state and cost, enough for the numbers. No Git runs.
    Numbers,
    /// Everything.
    Whole,
}

/// The project at `place` with the tasks of `sessions`, taken from `registry`.
pub fn project(
    place: Place<'_>,
    registry: Option<&Registry>,
    sessions: &[Session],
    depth: Depth,
    say: &Say,
) -> Project {
    let trust = Trust::of(&place.key.root);
    let mut tasks = Vec::new();
    if let Some(registry) = registry {
        let hosted = registry.host().list();
        let records = place
            .history
            .filter(|_| !hosted.is_empty())
            .map(|dir| Records::of(dir, &place.key.root));
        for s in sessions {
            let facts = match hosted.iter().find(|h| h.id == s.id) {
                Some(h) => hosted_facts(&place, trust, registry.host(), h, records.as_ref(), depth),
                None if s.kind == Kind::ClaudeCode => terminal_facts(),
                // It ended between the two looks, or it is no task.
                None => continue,
            };
            tasks.extend(Task::of(&place.key, s, facts, say));
        }
    }
    Project {
        key: place.key,
        name: place.name,
        window: place.window,
        portfolio: place.portfolio,
        trust,
        tasks,
        not_shown: None,
    }
}

/// Claude Code in a terminal: its host records neither changes nor cost, and its start is not
/// told, which matters to nobody, since its requests are answered in the terminal.
fn terminal_facts() -> Facts {
    Facts {
        agent: "claude-code".into(),
        started_at: 0,
        last_message: None,
        copy: WorkingCopy::ProjectFolder,
        changes: Known::Not(TERMINAL.into()),
        checks: Known::Not(TERMINAL.into()),
        cost: Known::Not(TERMINAL.into()),
        requests: Vec::new(),
        runs: false,
    }
}

fn hosted_facts(
    place: &Place<'_>,
    trust: Trust,
    host: &AgentHost,
    s: &AgentSnapshot,
    records: Option<&Records>,
    depth: Depth,
) -> Facts {
    let mut facts = Facts {
        agent: s.agent.clone(),
        started_at: s.started_at,
        cost: cost(s, records),
        requests: s
            .pending_approvals
            .iter()
            .map(|p| Request::of(&s.id, p))
            .collect(),
        runs: !s.exited,
        ..terminal_facts()
    };
    if depth == Depth::Numbers {
        return facts;
    }
    facts.last_message = last_message(host, s);
    let root = &place.key.root;
    let look;
    (look, facts.changes) = match &s.worktree {
        Some(name) => {
            facts.copy = WorkingCopy::Own {
                name: name.clone(),
                branch: format!("{}{name}", agent_worktree::BRANCH_PREFIX),
                folder: s.cwd.clone(),
            };
            let base = match trust {
                Trust::Trusted => agent_worktree::made_from(root, name),
                _ => None,
            };
            let look = sources::read_copy(trust, &s.cwd, base.as_deref());
            (look.state, look.changes)
        }
        None => (
            sources::read_state(trust, &s.cwd),
            match (trust, host.changes(&s.id)) {
                (Trust::Trusted, Ok(turns)) => Changes::of_turns(s.turns, &turns),
                (Trust::Trusted, Err(_)) => Known::Not("The session has ended".into()),
                _ => Known::Not(super::SAFE_MODE.into()),
            },
        ),
    };
    let own;
    let of_copy = if s.worktree.is_some() {
        own = place.history.map(|dir| Records::of(dir, &s.cwd));
        own.as_ref()
    } else {
        records
    };
    facts.checks = checks(place, s, of_copy, &look);
    facts
}

/// The newest message among the agent's kept output.
fn last_message(host: &AgentHost, s: &AgentSnapshot) -> Option<String> {
    let (_, entries, _) = host
        .read(&s.id, 0, crate::agent_host::OUTPUT_ENTRIES)
        .ok()?;
    entries
        .into_iter()
        .rev()
        .find(|e| e.kind == "message" && !e.text.trim().is_empty())
        .map(|e| e.text)
}

/// The session records of one folder.
struct Records<'a> {
    dir: &'a Path,
    root: &'a Path,
    /// They are written.
    on: bool,
    all: Vec<SessionSummary>,
}

impl<'a> Records<'a> {
    fn of(dir: &'a Path, root: &'a Path) -> Self {
        Self {
            dir,
            root,
            on: history::recording_on(dir, root),
            all: history::list_sessions(dir, root, 0, usize::MAX).sessions,
        }
    }

    fn lines(&self, id: &str) -> Vec<Line> {
        let mut out = Vec::new();
        let mut from = 0;
        while let Ok(page) = history::read_session(self.dir, self.root, id, from, PAGE, &[]) {
            out.extend(page.lines.into_iter().map(|l| l.line));
            match page.next {
                Some(next) if next > from => from = next,
                _ => break,
            }
        }
        out
    }
}

/// The newest recorded run for the working copy: of the merge queue, else of the check gates run
/// there since the session began.
fn checks(
    place: &Place<'_>,
    s: &AgentSnapshot,
    records: Option<&Records>,
    now: &Known<CopyState>,
) -> Known<Checks> {
    let tested = s.worktree.as_deref().and_then(|name| {
        let queue = queue::load(&place.key.root).ok()?;
        Run::of_queue(&queue, name)
    });
    let run = tested.or_else(|| {
        let records = records?;
        records
            .all
            .iter()
            .filter(|r| r.ended / 1000 >= s.started_at)
            .filter_map(|r| {
                let mut lines = records.lines(&r.id);
                lines.retain(|l| l.time / 1000 >= s.started_at);
                Run::of_history(&lines)
            })
            .max_by_key(|r| r.at)
    });
    match run {
        Some(run) => Checks::of(Some(&run), now),
        None if records.is_some_and(|r| r.on) => Known::Is(Checks::NotRun),
        // Without records it is not known that none ran.
        None => Known::Not(NO_HISTORY.into()),
    }
}

/// What the session cost by its own record. A record begins with the agent's first tool call or
/// ended turn; its name is the hosted id, which an earlier run of Ferris IDEA may have used too.
fn cost(s: &AgentSnapshot, records: Option<&Records>) -> Known<Cost> {
    let Some(records) = records.filter(|r| r.on) else {
        return Known::Not(NO_HISTORY.into());
    };
    let name = format!("hosted agent {}", s.id);
    let labelled = format!("{name}, ");
    let record = records
        .all
        .iter()
        .filter(|r| r.client == name || r.client.starts_with(&labelled))
        .filter(|r| r.started / 1000 >= s.started_at)
        .min_by_key(|r| r.started);
    match record {
        Some(r) => {
            let lines = records.lines(&r.id);
            Known::Is(Cost::of(lines.iter().map(|l| &l.event)))
        }
        None if s.turns == 0 => Known::Is(Cost::default()),
        None => Known::Not("Its turns are not recorded".into()),
    }
}
