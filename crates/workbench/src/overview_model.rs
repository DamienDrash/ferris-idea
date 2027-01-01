//! What the overview of all projects and tasks shows (`SPEC-0392`), without a window: the order of
//! the rows while someone is in the list, and states, numbers, changes and checks in words.

use std::collections::{HashMap, HashSet};

use ferris_idea_core::ai_sessions::{self as sessions, Status};
use ferris_idea_core::overview::kept::{GroupBy, Kept};
use ferris_idea_core::overview::{
    Changes, Checks, ComputerId, Known, Numbers, Overview, ProjectKey, SAFE_MODE, State, Task,
    TaskKey,
};
use ferris_idea_i18n::t;

use crate::overview_waiting_model::WaitKey;

/// The reason shown until the first look at a task has ended.
// not-shown: a mark, said with overview-not-read
pub const NOT_READ: &str = "Not read yet";

/// What a row stands for; it keeps the selection when rows come and go.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RowKey {
    /// A project's own row.
    Project(ProjectKey),
    /// The row over another group of tasks.
    Group(GroupKey),
    /// A task's.
    Task(TaskKey),
    /// One of "Waiting for you" (behaviour 13).
    Wait(WaitKey),
}

/// A group of tasks that is not a project (behaviour 21).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GroupKey {
    /// The tasks in a state.
    State(State),
    /// Those of a computer.
    Computer(ComputerId),
    /// Those of an agent, by its definition.
    Agent(String),
}

impl RowKey {
    /// The name under which a folded group is kept; none for a task.
    pub fn kept_name(&self) -> Option<String> {
        let computer = |id: &ComputerId| match id {
            ComputerId::This => "this".to_owned(),
            ComputerId::Paired(key) => key.clone(),
        };
        Some(match self {
            Self::Project(p) => {
                format!("project {} {}", computer(&p.computer), p.root.display()) // not-shown: a kept name
            }
            Self::Group(GroupKey::State(s)) => format!("state {}", s.word()), // not-shown: a kept name
            Self::Group(GroupKey::Computer(id)) => format!("computer {}", computer(id)), // not-shown: a kept name
            Self::Group(GroupKey::Agent(id)) => format!("agent {id}"), // not-shown: a kept name
            Self::Task(_) | Self::Wait(_) => return None,
        })
    }
}

/// What a row shows, by its place in the overview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// A group with so many tasks and the place of the first one.
    Group(usize, (usize, usize)),
    /// A project.
    Project(usize),
    /// A task of a project.
    Task(usize, usize),
}

/// A row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// What it stands for.
    pub key: RowKey,
    /// What it shows.
    pub at: At,
}

/// The rows as they stand on screen (behaviours 7 and 21).
#[derive(Debug, Default)]
pub struct Rows {
    /// The grouping and the folded groups, the person's.
    pub kept: Kept,
    /// Where each row stood when nobody was in the list.
    places: HashMap<RowKey, usize>,
    /// The group each task stood in then.
    groups: HashMap<TaskKey, GroupKey>,
}

/// The words of the filter: each has to be in a row (behaviour 21).
pub fn filter_words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_lowercase).collect()
}

fn matches(words: &[String], parts: &[&str]) -> bool {
    let all = parts.join("\n").to_lowercase();
    words.iter().all(|w| all.contains(w))
}

impl Rows {
    /// Forgets where the rows stood: the next ones stand by urgency.
    pub fn settle(&mut self) {
        self.places.clear();
        self.groups.clear();
    }

    fn group_of(&mut self, task: &Task) -> GroupKey {
        let by = self.kept.group_by;
        let now = || match by {
            GroupBy::Computer => GroupKey::Computer(task.key.project.computer.clone()),
            GroupBy::Agent => GroupKey::Agent(task.agent.clone()),
            GroupBy::State | GroupBy::Project => GroupKey::State(match task.state {
                State::Interrupted { .. } => State::Interrupted { resumable: false },
                state => state,
            }),
        };
        let kept = self.groups.entry(task.key.clone()).or_insert_with(now);
        kept.clone()
    }

    /// The rows of `overview` that have every one of `words`. While someone is in the list
    /// (`held`) no row moves away under the hand or changes its group: those there keep their
    /// order, new ones come after them. Folded groups open while a filter is set.
    pub fn of(&mut self, overview: &Overview, held: bool, words: &[String]) -> Vec<Row> {
        if !held {
            self.settle();
        }
        let mut heads: Vec<(Row, Vec<(usize, usize)>)> = Vec::new();
        let mut bare = Vec::new();
        for (p, row) in overview.projects.iter().enumerate() {
            let project = &row.project;
            let computer = overview.computers.get(&project.key.computer);
            let computer = computer.map_or("", |c| c.name.as_str());
            let head = Row {
                key: RowKey::Project(project.key.clone()),
                at: At::Project(p),
            };
            let tasks: Vec<(usize, usize)> = (project.tasks.iter().enumerate())
                .filter(|(_, t)| {
                    let title = t.title.as_deref().unwrap_or_default();
                    let state = state_word(t.state);
                    let parts = [title, &t.agent_name, &project.name, computer, &state];
                    matches(words, &parts)
                })
                .map(|(t, _)| (p, t))
                .collect();
            if tasks.is_empty() && !matches(words, &[&project.name, computer]) {
                continue;
            }
            if self.kept.group_by == GroupBy::Project {
                heads.push((head, tasks));
            } else if project.tasks.is_empty() {
                bare.push((head, tasks));
            } else {
                for (p, t) in tasks {
                    let key = RowKey::Group(self.group_of(&project.tasks[t]));
                    match heads.iter_mut().find(|(h, _)| h.key == key) {
                        Some((_, tasks)) => tasks.push((p, t)),
                        None => heads.push((
                            Row {
                                key,
                                at: At::Group(0, (p, t)),
                            },
                            vec![(p, t)],
                        )),
                    }
                }
            }
        }
        let task = |&(p, t): &(usize, usize)| &overview.projects[p].project.tasks[t];
        if self.kept.group_by != GroupBy::Project {
            for (head, tasks) in &mut heads {
                tasks.sort_by_key(|at| (task(at).state, task(at).since));
                head.at = At::Group(tasks.len(), tasks[0]);
            }
            heads.sort_by_cached_key(|(head, tasks)| {
                let first = tasks.first().map(task);
                let name = match &head.key {
                    RowKey::Group(GroupKey::Computer(id)) => {
                        let named = overview.computers.get(id).map(|c| c.name.to_lowercase());
                        // This computer first.
                        (*id != ComputerId::This, named)
                    }
                    RowKey::Group(GroupKey::Agent(_)) => {
                        (false, first.map(|t| t.agent_name.to_lowercase()))
                    }
                    _ => (false, None),
                };
                let state = match &head.key {
                    RowKey::Group(GroupKey::State(state)) => Some(*state),
                    _ => None,
                };
                (state, name)
            });
            // A project without a task has no state and no agent; it stays reachable.
            heads.append(&mut bare);
        }
        let place = |key: &RowKey| self.places.get(key).copied().unwrap_or(usize::MAX);
        // Both sorts are stable: without places the order stays the one above.
        heads.sort_by_key(|(head, _)| place(&head.key));
        let mut all = Vec::new();
        let mut hidden = HashSet::new();
        for (head, tasks) in heads {
            let folded = words.is_empty()
                && (head.key.kept_name()).is_some_and(|name| self.kept.folded.contains(&name));
            let mut rows: Vec<Row> = (tasks.iter())
                .map(|at| Row {
                    key: RowKey::Task(task(at).key.clone()),
                    at: At::Task(at.0, at.1),
                })
                .collect();
            rows.sort_by_key(|r| place(&r.key));
            all.push(head);
            if folded {
                hidden.extend(rows.iter().map(|r| r.key.clone()));
            }
            all.append(&mut rows);
        }
        self.places = (all.iter().enumerate())
            .map(|(i, r)| (r.key.clone(), i))
            .collect();
        all.retain(|r| !hidden.contains(&r.key));
        all
    }
}

/// The state in the person's language (behaviour 6).
pub fn state_word(state: State) -> String {
    match state {
        State::NeedsApproval => t!("overview-state-needs-approval"),
        State::NeedsInput => t!("overview-state-needs-input"),
        State::SignInNeeded => t!("overview-state-sign-in"),
        State::Error | State::ErrorDismissed => t!("overview-state-error"),
        State::NoSignOfLife => t!("overview-state-no-sign-of-life"),
        State::Interrupted { .. } => t!("overview-state-interrupted"),
        State::FinishedUnseen => t!("overview-state-finished"),
        State::Working => t!("overview-state-working"),
        State::Ready => t!("overview-state-ready"),
        State::Done => t!("overview-state-done"),
        State::Stopped => t!("overview-state-stopped"),
    }
}

/// The icon of a state, the AI Chat window's own.
pub fn state_icon(state: State) -> &'static str {
    match state {
        State::NeedsApproval => Status::NeedsApproval,
        State::NeedsInput => Status::NeedsInput,
        State::SignInNeeded => Status::SignInNeeded,
        State::Error | State::ErrorDismissed => Status::Error,
        State::NoSignOfLife => Status::NoSignOfLife,
        State::Working => Status::Working,
        State::Ready => Status::Ready,
        State::FinishedUnseen | State::Done => Status::Done,
        State::Interrupted { .. } | State::Stopped => Status::Stopped,
    }
    .icon()
}

/// "2 waiting", "1 running", "1 finished, not looked at", "1 interrupted": those there are, with
/// `always` the first two also when there are none.
pub fn number_words(n: &Numbers, always: bool) -> Vec<String> {
    let mut out = Vec::new();
    if always || n.waiting > 0 {
        out.push(t!("overview-waiting", count = n.waiting));
    }
    if always || n.running > 0 {
        out.push(t!("overview-running", count = n.running));
    }
    if n.finished_unseen > 0 {
        out.push(t!("overview-finished", count = n.finished_unseen));
    }
    if n.interrupted > 0 {
        out.push(t!("overview-interrupted", count = n.interrupted));
    }
    out
}

/// A value in words, or why it is not known (behaviour 5).
pub fn known_words<T>(value: &Known<T>, words: impl FnOnce(&T) -> Vec<String>) -> Vec<String> {
    match value {
        Known::Is(v) => words(v),
        Known::Not(why) if why == SAFE_MODE => vec![t!("overview-safe-mode-not-read")],
        Known::Not(why) if why == NOT_READ => vec![t!("overview-not-read")],
        Known::Not(why) => vec![why.clone()],
    }
}

/// What a task changed (behaviour 8).
pub fn changes_words(changes: &Known<Changes>) -> Vec<String> {
    known_words(changes, |c| {
        if c.files == 0 && c.commits.unwrap_or(0) == 0 {
            return vec![if c.incomplete {
                t!("overview-changes-incomplete")
            } else {
                t!("overview-no-changes")
            }];
        }
        let mut lines = vec![t!("overview-files", count = c.files)];
        let mut second = format!("+{} −{}", c.added, c.removed);
        if let Some(n) = c.commits.filter(|n| *n > 0) {
            second = format!("{second} · {}", t!("overview-commits", count = n));
        }
        lines.push(second);
        if c.without_lines > 0 {
            lines.push(t!("overview-without-lines", count = c.without_lines));
        }
        if let Some(turn) = c.since_turn {
            lines.push(t!("overview-since-turn", turn = turn));
        }
        if c.incomplete {
            lines.push(t!("overview-changes-incomplete"));
        }
        lines
    })
}

/// "40 s", "3 min", then the time of day, and after a day the date with it: "10:15" alone would
/// then be read as today's.
pub fn age_words(since: u64, now: u64, offset: i64) -> String {
    let age = sessions::age(since, now, offset);
    if now.saturating_sub(since) < 86_400 {
        return age;
    }
    let local = (since as i64).saturating_add(offset);
    format!("{} {age}", ferris_idea_core::context_pack::date(local))
}

/// Its newest recorded check run with its time (behaviour 9).
pub fn checks_words(checks: &Known<Checks>, now: u64, offset: i64) -> Vec<String> {
    // A time of day, never "3 min": "Passed" is about that moment.
    let at = |at: &u64| age_words(*at, now.max(at.saturating_add(3_600)), offset);
    known_words(checks, |checks| match checks {
        Checks::NotRun => vec![t!("overview-checks-not-run")],
        Checks::Passed { at: when } => vec![
            t!("overview-checks-passed"),
            t!("overview-checks-for-this-state", time = at(when)),
        ],
        Checks::Failed { at: when, gate } => {
            vec![t!("overview-checks-failed", gate = gate), at(when)]
        }
        Checks::OutOfDate { at: when, .. } => vec![
            t!("overview-checks-out-of-date"),
            t!("overview-checks-changed-since", time = at(when)),
        ],
    })
}

/// The agent's own words, marked as such (behaviour 11); without any, the state's sentence.
pub fn message_words(t: &Task) -> String {
    match &t.last_message {
        Some(words) if t.state.runs() => format!("{}: {words}", t.agent_name),
        Some(words) => t!("overview-agent-says", agent = &t.agent_name, words = words),
        None => t.sentence.clone(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;

    use ferris_idea_core::overview::{
        Computer, ComputerId, Cost, Link, Project, Trust, WorkingCopy,
    };

    use super::*;

    pub(crate) fn project(name: &str, state: State) -> Project {
        let key = ProjectKey {
            computer: ComputerId::This,
            root: PathBuf::from("/w").join(name),
        };
        let unknown = || "unknown".to_owned();
        Project {
            tasks: vec![Task {
                key: TaskKey {
                    project: key.clone(),
                    session: "a".into(),
                    started_at: 1,
                },
                agent: "fake".into(),
                agent_name: "Fake".into(),
                title: None,
                state,
                since: 1,
                sentence: String::new(),
                last_message: None,
                copy: WorkingCopy::ProjectFolder,
                changes: Known::Not(unknown()),
                checks: Known::Not(unknown()),
                cost: Known::Is(Cost::default()),
                requests: Vec::new(),
                runs: true,
            }],
            key,
            name: name.into(),
            window: true,
            portfolio: false,
            trust: Trust::Trusted,
            not_shown: None,
        }
    }

    pub(crate) fn overview(projects: Vec<Project>) -> Overview {
        let this = Computer {
            id: ComputerId::This,
            name: "This computer".into(),
            link: Link::Live,
        };
        Overview::build(vec![this], projects)
    }

    fn names(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|r| match &r.key {
                RowKey::Project(p) => p.root.display().to_string(),
                RowKey::Task(t) => format!("{} {}", t.project.root.display(), t.session),
                RowKey::Group(g) => format!("{g:?}"),
                RowKey::Wait(w) => format!("waits: {}", w.task.session),
            })
            .collect()
    }

    /// SPEC-0392 behaviours 7 and 21: the most urgent project first; while someone is in the list
    /// no row moves and a new one comes last; afterwards they stand by urgency again.
    #[test]
    fn no_row_moves_under_the_hand() {
        let mut rows = Rows::default();
        let first = overview(vec![
            project("a", State::Working),
            project("b", State::Ready),
        ]);
        assert_eq!(
            names(&rows.of(&first, true, &[])),
            ["/w/a", "/w/a a", "/w/b", "/w/b a"]
        );
        let later = overview(vec![
            project("a", State::Working),
            project("b", State::NeedsApproval),
            project("c", State::Error),
        ]);
        assert_eq!(
            names(&rows.of(&later, true, &[])),
            ["/w/a", "/w/a a", "/w/b", "/w/b a", "/w/c", "/w/c a"]
        );
        assert_eq!(
            names(&rows.of(&later, false, &[])),
            ["/w/b", "/w/b a", "/w/c", "/w/c a", "/w/a", "/w/a a"]
        );
    }

    /// Behaviour 23: a folded project keeps its row and loses its tasks'.
    #[test]
    fn a_folded_project_keeps_its_row() {
        let mut rows = Rows::default();
        let two = overview(vec![
            project("a", State::Working),
            project("b", State::Ready),
        ]);
        let first = RowKey::Project(two.projects[0].project.key.clone());
        rows.kept.folded.extend(first.kept_name());
        assert_eq!(
            names(&rows.of(&two, false, &[])),
            ["/w/a", "/w/b", "/w/b a"]
        );
    }

    /// Behaviour 21: by state, computer and agent every task stands once, under its group, the most
    /// urgent first; a project without a task stays there; no task changes its group under the
    /// hand.
    #[test]
    fn tasks_are_grouped_and_stay_in_their_group() {
        let mut empty = project("c", State::Ready);
        empty.tasks.clear();
        let first = overview(vec![
            project("a", State::Working),
            project("b", State::Ready),
            empty.clone(),
        ]);
        let mut rows = Rows::default();
        rows.kept.group_by = GroupBy::State;
        assert_eq!(
            names(&rows.of(&first, false, &[])),
            ["State(Working)", "/w/a a", "State(Ready)", "/w/b a", "/w/c"]
        );
        let later = overview(vec![
            project("a", State::Working),
            project("b", State::Error),
            empty,
        ]);
        let of = |rows: &mut Rows, held| names(&rows.of(&later, held, &[]));
        assert_eq!(
            of(&mut rows, true),
            ["State(Working)", "/w/a a", "State(Ready)", "/w/b a", "/w/c"]
        );
        assert_eq!(
            of(&mut rows, false),
            ["State(Error)", "/w/b a", "State(Working)", "/w/a a", "/w/c"]
        );
        rows.kept.group_by = GroupBy::Agent;
        assert_eq!(
            of(&mut rows, false),
            ["Agent(\"fake\")", "/w/b a", "/w/a a", "/w/c"]
        );
        rows.kept.group_by = GroupBy::Computer;
        assert_eq!(
            of(&mut rows, false),
            ["Computer(This)", "/w/b a", "/w/a a", "/w/c"]
        );
    }

    /// Behaviour 21: every word has to be in a row, in any case; a project stays with a task that
    /// has them and alone when its own name has; what is folded opens.
    #[test]
    fn the_filter_looks_in_task_agent_project_computer_and_state() {
        let two = overview(vec![
            project("alpha", State::Working),
            project("beta", State::Ready),
        ]);
        let mut rows = Rows::default();
        let head = RowKey::Project(two.projects[0].project.key.clone());
        rows.kept.folded.extend(head.kept_name());
        let mut of = |text: &str| names(&rows.of(&two, false, &filter_words(text)));
        assert_eq!(of("ALPHA fake"), ["/w/alpha", "/w/alpha a"]);
        assert_eq!(of("ready"), ["/w/beta", "/w/beta a"]);
        assert_eq!(of("this computer").len(), 4);
        assert!(of("alpha beta").is_empty());
        assert_eq!(of("  "), ["/w/alpha", "/w/beta", "/w/beta a"]);
    }

    /// Behaviours 5, 8 and 9: what is not known says why, and a result says what it is about.
    #[test]
    fn values_are_said_in_words() {
        assert_eq!(
            changes_words(&Known::Not(SAFE_MODE.into())),
            ["Safe mode: not read"]
        );
        let changes = Changes {
            files: 2,
            added: 10,
            removed: 3,
            commits: Some(1),
            ..Changes::default()
        };
        assert_eq!(
            changes_words(&Known::Is(changes)),
            ["2 files", "+10 −3 · 1 commit"]
        );
        assert_eq!(
            changes_words(&Known::Is(Changes::default())),
            ["No changes"]
        );
        let failed = Known::Is(Checks::Failed {
            at: 36_900,
            gate: "lint".into(),
        });
        assert_eq!(checks_words(&failed, 36_950, 0), ["Failed: lint", "10:15"]);
        let old = Known::Is(Checks::OutOfDate {
            at: 36_900,
            passed: true,
        });
        assert_eq!(
            checks_words(&old, 36_950, 0),
            ["Out of date", "changed since 10:15"]
        );
        // Of another day: the time alone would be read as today's.
        assert_eq!(
            checks_words(&old, 36_900 + 86_400, 0),
            ["Out of date", "changed since 1970-01-01 10:15"]
        );
        assert_eq!(age_words(36_900, 36_960, 0), "1 min");
    }
}
