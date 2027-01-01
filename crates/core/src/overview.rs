//! The overview of all projects and tasks (`SPEC-0392`), as a pure model: computers, projects and
//! tasks with everything known of them and the time come in, sorted rows and numbers go out.
//!
//! [`Overview::build`] reads no file, starts no program and asks no network, so a window may call
//! it on its own thread. What needs the disk or Git is gathered before, in the background:
//! [`canonical_root`], [`Trust::of`] and [`sources::read_copy`] say so.
//!
//! Nothing here allows a request: [`Overview::request`] only says whether the one a person was
//! shown still is the one that waits (behaviour 16).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::agent_host::PendingPermission;
use crate::ai_sessions::{self, Kind, Say, Session, Status};

pub mod kept;
pub mod local;
pub mod looks;
pub mod sources;

pub use looks::Looks;
pub use sources::{Changes, Checks, CopyState, Cost, Run};

/// The reason shown for what Git would have to tell of an untrusted project (behaviour 5).
pub const SAFE_MODE: &str = "Safe mode: not read";
/// The answer when another request waits than the one shown (behaviour 16).
pub const GONE: &str = "This request has gone";
/// The longest last message, in characters (behaviour 11).
const MESSAGE_CHARS: usize = 120;
/// As much of a message is masked before it is cut to its one line.
const MESSAGE_READ: usize = 2_000;

/// A computer (behaviour 1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComputerId {
    /// This one.
    This,
    /// A paired one, by the fingerprint of its host key.
    Paired(String),
}

/// Whether a computer answers now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// It does.
    Live,
    /// It does not.
    Lost {
        /// When it answered last, in Unix seconds of this computer's clock.
        as_of: u64,
        /// Why it is lost.
        why: String,
    },
}

/// A computer with its name and link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Computer {
    /// Which one.
    pub id: ComputerId,
    /// Its name.
    pub name: String,
    /// Whether it answers.
    pub link: Link,
}

/// A project: a computer and the canonical root there, never a window (behaviour 1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectKey {
    /// Where it is.
    pub computer: ComputerId,
    /// Its root there, links resolved ([`canonical_root`]).
    pub root: PathBuf,
}

/// The root of a project of this computer with its links resolved, so that a folder named by two
/// paths is one project (AK-2). Reads the disk: not for the UI thread.
pub fn canonical_root(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Whether Git may be asked in a project; the later value wins when two sources differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trust {
    /// The person trusts it.
    Trusted,
    /// Not known: treated as not trusted.
    Unknown,
    /// Not trusted.
    SafeMode,
}

impl Trust {
    /// The trust of the project at `root` on this computer; asks nothing and gives none
    /// (behaviour 3). Reads the trust file: not for the UI thread.
    pub fn of(root: &Path) -> Self {
        if crate::trust::allows_project_code(root) {
            Trust::Trusted
        } else {
            Trust::SafeMode
        }
    }
}

/// A value, or why it is not known; never a guessed zero (behaviour 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Known<T> {
    /// The value.
    Is(T),
    /// The reason, as shown.
    Not(String),
}

impl<T> Known<T> {
    /// The value, when known.
    pub fn is(&self) -> Option<&T> {
        match self {
            Known::Is(v) => Some(v),
            Known::Not(_) => None,
        }
    }
}

/// A task's state; the order is the urgency (behaviour 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum State {
    /// A permission request waits.
    NeedsApproval,
    /// The agent asks the person something.
    NeedsInput,
    /// The person has to sign in.
    SignInNeeded,
    /// It failed.
    Error,
    /// Working, but nothing came for a while.
    NoSignOfLife,
    /// It ended with Ferris IDEA (M26.3).
    Interrupted {
        /// The agent can load its session again.
        resumable: bool,
    },
    /// Ready or Done with a finished turn the person has not seen.
    FinishedUnseen,
    /// Working.
    Working,
    /// Waiting for the next message.
    Ready,
    /// Ended normally.
    Done,
    /// Ended by the person.
    Stopped,
    /// It failed and the person dismissed that: it no longer waits.
    ErrorDismissed,
}

impl State {
    /// The state of a session of the registry.
    pub fn of(s: &Session) -> Self {
        match s.status {
            Status::NeedsApproval => State::NeedsApproval,
            Status::NeedsInput => State::NeedsInput,
            Status::SignInNeeded => State::SignInNeeded,
            Status::Error if s.needs_you => State::Error,
            Status::Error => State::ErrorDismissed,
            Status::NoSignOfLife => State::NoSignOfLife,
            Status::Working => State::Working,
            Status::Ready | Status::Done if s.unseen => State::FinishedUnseen,
            Status::Ready => State::Ready,
            Status::Done => State::Done,
            Status::Stopped => State::Stopped,
        }
    }

    /// Its word, the same as in the AI Chat window where that has the state.
    pub fn word(self) -> &'static str {
        match self {
            State::NeedsApproval => Status::NeedsApproval.word(),
            State::NeedsInput => Status::NeedsInput.word(),
            State::SignInNeeded => Status::SignInNeeded.word(),
            State::Error | State::ErrorDismissed => Status::Error.word(),
            State::NoSignOfLife => Status::NoSignOfLife.word(),
            State::Interrupted { .. } => "Interrupted",
            State::FinishedUnseen => "Finished, not looked at",
            State::Working => Status::Working.word(),
            State::Ready => Status::Ready.word(),
            State::Done => Status::Done.word(),
            State::Stopped => Status::Stopped.word(),
        }
    }

    /// Whether it waits for the person.
    pub fn waits(self) -> bool {
        matches!(
            self,
            State::NeedsApproval | State::NeedsInput | State::SignInNeeded | State::Error
        )
    }

    /// Whether it runs, No sign of life included (behaviour 7).
    pub fn runs(self) -> bool {
        matches!(self, State::Working | State::NoSignOfLife)
    }

    /// Whether a task in it lists its project without a window (behaviour 2).
    fn lists(self) -> bool {
        self.waits()
            || self.runs()
            || matches!(self, State::Interrupted { .. } | State::FinishedUnseen)
    }
}

/// A task's working copy (behaviour 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkingCopy {
    /// The project folder.
    ProjectFolder,
    /// One of its own.
    Own {
        /// Its name.
        name: String,
        /// Its branch.
        branch: String,
        /// Its folder.
        folder: PathBuf,
    },
}

/// A task: one agent session of a project. A session started again under the same id is another
/// task, told apart by `started_at`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TaskKey {
    /// Its project.
    pub project: ProjectKey,
    /// The session's id.
    pub session: String,
    /// When it was started (Unix seconds).
    pub started_at: u64,
}

/// What a waiting request asks for. The words are the agent's, whole and as sent: a view draws
/// them as plain text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// To run a command.
    Command {
        /// The whole command.
        text: String,
        /// The whole folder, when the agent says.
        folder: Option<String>,
    },
    /// To change files.
    Edit {
        /// The files as the agent named them.
        files: Vec<String>,
    },
    /// Something else, or a command the agent did not tell.
    Other {
        /// The request's title.
        title: String,
    },
}

/// A waiting request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The host's number of it.
    pub number: u64,
    /// When it was asked (Unix seconds).
    pub asked_at: u64,
    /// What it asks for.
    pub asked: Asked,
    /// Its mark ([`seen_mark`]).
    pub mark: String,
    /// The agent takes a yes for this one time.
    pub can_allow: bool,
    /// The agent takes a no.
    pub can_refuse: bool,
    /// The person refused a similar one in this turn.
    pub refused_before: bool,
}

impl Request {
    /// The request `p` of agent `id`.
    pub fn of(id: &str, p: &PendingPermission) -> Self {
        let asked = match (&p.command, p.kind.as_str()) {
            (Some(text), "execute") => Asked::Command {
                text: text.clone(),
                folder: p.cwd.clone(),
            },
            (_, "edit" | "delete" | "move") => Asked::Edit {
                files: p.diffs.iter().map(|d| d.path.clone()).collect(),
            },
            _ => Asked::Other {
                title: p.title.clone(),
            },
        };
        Self {
            number: p.request,
            asked_at: p.asked_at,
            asked,
            mark: seen_mark(id, p),
            can_allow: p.options.iter().any(|o| o.kind == "allow_once"),
            can_refuse: p.options.iter().any(|o| o.kind.starts_with("reject_")),
            refused_before: p.similar_refused.is_some(),
        }
    }
}

/// The mark of a request as it is shown (`SPEC-0324` behaviour 9c): SHA-256 over the agent's id
/// and everything the request holds, unmasked, with the time it was asked, so the same number
/// after a new start has another mark.
pub fn seen_mark(id: &str, p: &PendingPermission) -> String {
    let all = serde_json::json!([id, p]).to_string();
    Sha256::digest(all.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// What is known of a task beside its session.
#[derive(Debug, Clone)]
pub struct Facts {
    /// The definition the agent was started from, for grouping.
    pub agent: String,
    /// When the session was started (Unix seconds).
    pub started_at: u64,
    /// The agent's newest message, as sent.
    pub last_message: Option<String>,
    /// Its working copy.
    pub copy: WorkingCopy,
    /// What it changed.
    pub changes: Known<Changes>,
    /// Its newest recorded check run.
    pub checks: Known<Checks>,
    /// What it cost.
    pub cost: Known<Cost>,
    /// Its waiting requests.
    pub requests: Vec<Request>,
    /// Its agent runs in this program, which can end it (`SPEC-0393` behaviour 10).
    pub runs: bool,
}

/// One task's row.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    /// Which one.
    pub key: TaskKey,
    /// The definition its agent was started from.
    pub agent: String,
    /// The agent's name.
    pub agent_name: String,
    /// The first line of its first prompt.
    pub title: Option<String>,
    /// Its state.
    pub state: State,
    /// When the state began (Unix seconds).
    pub since: u64,
    /// The status sentence of `SPEC-0363` behaviour 9.
    pub sentence: String,
    /// The agent's own words, one line: its present step while it works, else its newest message
    /// (behaviour 11); masked, without control codes.
    pub last_message: Option<String>,
    /// Its working copy.
    pub copy: WorkingCopy,
    /// What it changed (behaviour 8).
    pub changes: Known<Changes>,
    /// Its newest recorded check run (behaviour 9).
    pub checks: Known<Checks>,
    /// What it cost since it began (behaviour 10).
    pub cost: Known<Cost>,
    /// Its waiting requests.
    pub requests: Vec<Request>,
    /// Its agent runs in this program, which can end it (`SPEC-0393` behaviour 10).
    pub runs: bool,
}

impl Task {
    /// The task of session `s` in `project`; none for a chat without an agent and for a Claude
    /// Code session of an earlier run, which are no tasks.
    pub fn of(project: &ProjectKey, s: &Session, facts: Facts, say: &Say) -> Option<Self> {
        if matches!(s.kind, Kind::Chat | Kind::ClaudeCodeEarlier) {
            return None;
        }
        let words = if s.status.running() {
            s.step.as_deref()
        } else {
            facts.last_message.as_deref()
        };
        Some(Self {
            key: TaskKey {
                project: project.clone(),
                session: s.id.clone(),
                started_at: facts.started_at,
            },
            agent: facts.agent,
            agent_name: agent_words(&s.name, say).unwrap_or_default(),
            title: s.title.as_deref().and_then(|t| agent_words(t, say)),
            state: State::of(s),
            since: s.since,
            sentence: s.sentence(say),
            last_message: words.and_then(|w| agent_words(w, say)),
            copy: facts.copy,
            changes: facts.changes,
            checks: facts.checks,
            cost: facts.cost,
            requests: facts.requests,
            runs: facts.runs,
        })
    }
}

/// Agent words as one line, masked before they are cut, so that no secret loses the end by which
/// it is known.
fn agent_words(text: &str, say: &Say) -> Option<String> {
    let text = text.trim_start();
    let end = text
        .char_indices()
        .nth(MESSAGE_READ)
        .map_or(text.len(), |(at, _)| at);
    let start = &text[..end];
    // Plain text, by far the most, holds nothing to take out.
    let plain = |b: u8| matches!(b, b' '..=b'~' | b'\n' | b'\t');
    let masked = if start.bytes().all(plain) {
        (say.mask)(start)
    } else {
        (say.mask)(&ai_sessions::clean(start))
    };
    let line = masked.lines().map(str::trim).find(|l| !l.is_empty())?;
    Some(match line.char_indices().nth(MESSAGE_CHARS) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line.to_owned(),
    })
}

/// What one source knows of a project. Several may name the same one: they are joined.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    /// Which one.
    pub key: ProjectKey,
    /// Its name.
    pub name: String,
    /// A window shows it.
    pub window: bool,
    /// It is in the person's portfolio.
    pub portfolio: bool,
    /// Whether Git may be asked.
    pub trust: Trust,
    /// Its tasks.
    pub tasks: Vec<Task>,
    /// Why its tasks are not shown, when they are not.
    pub not_shown: Option<String>,
}

/// The numbers of tasks (behaviour 7).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Numbers {
    /// Tasks that wait for the person.
    pub waiting: usize,
    /// Tasks that run.
    pub running: usize,
    /// Tasks finished and not looked at.
    pub finished_unseen: usize,
    /// Tasks that ended with Ferris IDEA.
    pub interrupted: usize,
    /// What they cost.
    pub cost: Cost,
}

impl Numbers {
    fn count(&mut self, t: &Task) {
        self.waiting += usize::from(t.state.waits());
        self.running += usize::from(t.state.runs());
        self.finished_unseen += usize::from(t.state == State::FinishedUnseen);
        self.interrupted += usize::from(matches!(t.state, State::Interrupted { .. }));
        match &t.cost {
            Known::Is(c) => self.cost.add(c),
            Known::Not(_) => self.cost.unknown_tasks += 1,
        }
    }
}

/// One project's rows.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectRow {
    /// The project; its tasks stand by urgency, then longest first.
    pub project: Project,
    /// Its most urgent state; none without a task.
    pub state: Option<State>,
    /// Its numbers: for a lost computer those of its last known state.
    pub numbers: Numbers,
}

/// Whether something may be done with a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Yes.
    Yes,
    /// No, and why, as shown.
    No(String),
}

/// A person's answer to a request, as the row held it (behaviour 16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The task it belonged to.
    pub task: TaskKey,
    /// The request's number.
    pub number: u64,
    /// Its mark.
    pub mark: String,
}

/// The whole overview at one time.
#[derive(Debug, Clone, PartialEq)]
pub struct Overview {
    /// The computers, by id.
    pub computers: BTreeMap<ComputerId, Computer>,
    /// The projects: by most urgent state, then name; those of lost computers last.
    pub projects: Vec<ProjectRow>,
    /// The tasks that wait for the person on computers that answer, longest wait first
    /// (behaviour 13): places in `projects` and in the project's tasks.
    pub waiting: Vec<(usize, usize)>,
    /// The numbers for now.
    pub now: Numbers,
    /// The numbers of lost computers' last known states.
    pub last_known: Numbers,
}

impl Overview {
    /// Puts the overview together. A project of a computer that is not in `computers`, one whose
    /// pairing was forgotten, is left out.
    pub fn build(computers: Vec<Computer>, sources: Vec<Project>) -> Self {
        let mut out = Self {
            computers: computers.into_iter().map(|c| (c.id.clone(), c)).collect(),
            projects: Vec::new(),
            waiting: Vec::new(),
            now: Numbers::default(),
            last_known: Numbers::default(),
        };
        for project in joined(sources) {
            if !out.computers.contains_key(&project.key.computer) {
                continue;
            }
            let listed = project.window
                || project.portfolio
                || project.tasks.iter().any(|t| t.state.lists());
            if listed {
                out.projects.push(row(project));
            }
        }
        // Without a task there is no state, and the project stands behind those that have one.
        let lost: BTreeSet<ComputerId> = out
            .computers
            .values()
            .filter(|c| c.link != Link::Live)
            .map(|c| c.id.clone())
            .collect();
        out.projects.sort_by_cached_key(|r| {
            (
                lost.contains(&r.project.key.computer),
                r.state.is_none(),
                r.state,
                r.project.name.to_lowercase(),
                r.project.key.clone(),
            )
        });
        for (p, r) in out.projects.iter().enumerate() {
            let gone = lost.contains(&r.project.key.computer);
            for (t, task) in r.project.tasks.iter().enumerate() {
                if gone {
                    out.last_known.count(task);
                } else {
                    out.now.count(task);
                    if task.state.waits() {
                        out.waiting.push((p, t));
                    }
                }
            }
        }
        let projects = &out.projects;
        out.waiting.sort_by_key(|&(p, t)| {
            let task = &projects[p].project.tasks[t];
            (task.since, &task.key)
        });
        out
    }

    /// Whether a row of `project` may have buttons; for a lost computer it has none
    /// (behaviour 12). `now` and `offset` as in [`Say`].
    pub fn can_act(&self, project: &ProjectKey, now: u64, offset: i64) -> Act {
        match self.computers.get(&project.computer) {
            None => Act::No("This computer is not paired".into()),
            Some(Computer {
                link: Link::Live, ..
            }) => Act::Yes,
            Some(Computer {
                name,
                link: Link::Lost { as_of, .. },
                ..
            }) => Act::No(format!(
                "No connection to {name} {}",
                since_words(*as_of, now, offset)
            )),
        }
    }

    /// The state of `task` in words: of a lost computer as past (behaviour 12).
    pub fn state_words(&self, task: &Task) -> String {
        let word = task.state.word();
        match self
            .computers
            .get(&task.key.project.computer)
            .map(|c| &c.link)
        {
            Some(Link::Live) => word.to_owned(),
            _ => format!("Was: {}", word.to_lowercase()),
        }
    }

    /// The request the person was shown, when exactly that one still waits; otherwise why it can
    /// not be answered. This allows nothing: the caller answers it as the person's act.
    pub fn request(&self, shown: &Shown, now: u64, offset: i64) -> Result<&Request, String> {
        if let Act::No(why) = self.can_act(&shown.task.project, now, offset) {
            return Err(why);
        }
        self.projects
            .iter()
            .filter(|r| r.project.key == shown.task.project)
            .flat_map(|r| &r.project.tasks)
            .filter(|t| t.key == shown.task)
            .flat_map(|t| &t.requests)
            .find(|r| r.number == shown.number && r.mark == shown.mark)
            .ok_or_else(|| GONE.to_owned())
    }
}

/// Joins what several sources know of the same project. A session named twice stays once.
fn joined(sources: Vec<Project>) -> impl Iterator<Item = Project> {
    let mut all: BTreeMap<ProjectKey, Project> = BTreeMap::new();
    for p in sources {
        let Some(have) = all.get_mut(&p.key) else {
            all.insert(p.key.clone(), p);
            continue;
        };
        have.window |= p.window;
        have.portfolio |= p.portfolio;
        have.trust = have.trust.max(p.trust);
        have.not_shown = have.not_shown.take().or(p.not_shown);
        have.tasks.extend(p.tasks);
    }
    for p in all.values_mut() {
        let mut had = BTreeSet::new();
        p.tasks.retain(|t| had.insert(t.key.clone()));
    }
    all.into_values()
}

fn row(mut project: Project) -> ProjectRow {
    project
        .tasks
        .sort_by(|a, b| (a.state, a.since, &a.key).cmp(&(b.state, b.since, &b.key)));
    let mut numbers = Numbers::default();
    for t in &project.tasks {
        numbers.count(t);
    }
    ProjectRow {
        state: project.tasks.first().map(|t| t.state),
        numbers,
        project,
    }
}

/// "for 3 min", "since 10:15", "for 2 days": a time of day alone would mislead after a day.
fn since_words(since: u64, now: u64, offset: i64) -> String {
    match now.saturating_sub(since) {
        0..3_600 => format!("for {}", ai_sessions::age(since, now, offset)),
        3_600..86_400 => format!("since {}", ai_sessions::age(since, now, offset)),
        s if s < 2 * 86_400 => "for 1 day".into(),
        s => format!("for {} days", s / 86_400),
    }
}

#[cfg(test)]
mod tests;
