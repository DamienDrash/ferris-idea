//! What the overview of all projects and tasks shows (`SPEC-0392`), read once for all windows of
//! the process: the projects with a window, those of the portfolio and those with sessions here.
//!
//! The states are read once a second. What a task changed, was checked with and cost needs Git and
//! the disk: that is read apart, only while an overview is in view and at most once in five
//! seconds (behaviour 8), so that a slow repository never holds back a new request. Both run in
//! the background; the UI thread only names the windows and gets the finished overview.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_core::ai_sessions::{self as sessions, Say};
use ferris_idea_core::overview::local::{self, Depth, Place};
use ferris_idea_core::overview::looks::COPY_EVERY;
use ferris_idea_core::overview::{
    Changes, Checks, Computer, ComputerId, Cost, Known, Link, Overview, Project, ProjectKey, Task,
    TaskKey, WorkingCopy, canonical_root,
};
use ferris_idea_core::{agent_keeper, agent_stop, cockpit_settings, session_history};
use ferris_idea_i18n::t;
use gpui::{App, AppContext, Context, Entity, Global, WeakEntity};

use crate::overview_model::NOT_READ;

/// How often the states are read.
const STATES_EVERY: Duration = Duration::from_secs(1);

/// For how many seconds an overview counts as in view after it was drawn. It is drawn again with
/// every read of the states, unless it is covered, closed or in a window nobody sees.
const IN_VIEW: u64 = 2;

struct Shared(WeakEntity<OverviewFeed>);

impl Global for Shared {}

/// What Git and the disk say of a task.
#[derive(Clone)]
struct Details {
    last_message: Option<String>,
    copy: WorkingCopy,
    changes: Known<Changes>,
    checks: Known<Checks>,
    cost: Known<Cost>,
}

impl Details {
    fn of(t: Task) -> (TaskKey, Self) {
        let details = Self {
            last_message: t.last_message,
            copy: t.copy,
            changes: t.changes,
            checks: t.checks,
            cost: t.cost,
        };
        (t.key, details)
    }
}

/// What a read needs from the UI thread.
#[derive(Clone)]
struct Asked {
    windows: Vec<PathBuf>,
    grant: Option<PathBuf>,
    offset: i64,
}

/// The agents that run in projects without a window (`SPEC-0393` behaviour 8), also those that only
/// wait for their next message.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WithoutWindow {
    /// How many run.
    pub agents: usize,
    /// How many of them wait for the person's answer.
    pub waiting: usize,
}

impl WithoutWindow {
    /// As the keeper has them now. Asks every host: only in the background.
    pub(crate) fn now() -> Self {
        let kept = agent_keeper::kept();
        Self {
            agents: kept.iter().map(|k| k.agents.len()).sum(),
            waiting: kept.iter().map(|k| k.waiting()).sum(),
        }
    }

    /// "2 agents without a window"; `None` when there is none.
    pub fn words(self) -> Option<String> {
        (self.agents > 0).then(|| t!("overview-without-window", count = self.agents))
    }

    /// What the button of the overview is called with `waiting` tasks that wait in all projects.
    pub(crate) fn button_name(self, waiting: usize) -> String {
        let name = match waiting {
            0 => t!("overview-title"),
            n => t!("overview-button-waiting", count = n),
        };
        let all: Vec<String> = [Some(name), self.words()].into_iter().flatten().collect();
        all.join(", ")
    }
}

/// The overview, shared by the windows; it goes with the last one that holds it.
pub struct OverviewFeed {
    overview: Arc<Overview>,
    without_window: WithoutWindow,
    stopped: bool,
    read_once: bool,
    details: Arc<HashMap<TaskKey, Details>>,
    drawn_at: Rc<Cell<u64>>,
    reading_states: bool,
    reading_details: bool,
    details_at: Option<u64>,
}

/// The one feed of the process.
pub fn shared(cx: &mut App) -> Entity<OverviewFeed> {
    let there = cx.try_global::<Shared>().and_then(|s| s.0.upgrade());
    there.unwrap_or_else(|| {
        let feed = cx.new(OverviewFeed::new);
        cx.set_global(Shared(feed.downgrade()));
        feed
    })
}

impl OverviewFeed {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            // A window being made is not looked at from within its own making.
            while this.update(cx, Self::read).is_ok() {
                cx.background_executor().timer(STATES_EVERY).await;
            }
        })
        .detach();
        Self {
            overview: Arc::new(Overview::build(Vec::new(), Vec::new())),
            without_window: WithoutWindow::default(),
            stopped: false,
            read_once: false,
            details: Arc::default(),
            drawn_at: Rc::default(),
            reading_states: false,
            reading_details: false,
            details_at: None,
        }
    }

    /// The overview as last read.
    pub fn overview(&self) -> &Arc<Overview> {
        &self.overview
    }

    /// The agents without a window as last read.
    pub fn without_window(&self) -> WithoutWindow {
        self.without_window
    }

    /// Whether the person stopped all agents and has not resumed them (`SPEC-0367` behaviour 4).
    pub(crate) fn stopped(&self) -> bool {
        self.stopped
    }

    /// Whether a read has finished.
    pub fn read_once(&self) -> bool {
        self.read_once
    }

    /// Where a view notes when it was drawn (Unix seconds): changes, checks and costs are read
    /// only for an overview in view.
    pub(crate) fn drawn_at(&self) -> Rc<Cell<u64>> {
        self.drawn_at.clone()
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let asked = Asked {
            windows: crate::project_windows::workbenches(cx)
                .iter()
                .filter_map(|b| b.read(cx).local_root().map(Path::to_path_buf))
                .collect(),
            grant: crate::inbox_view::grant_file(cx),
            offset: crate::git_log_model::local_offset_cached(),
        };
        self.read_details(&asked, cx);
        self.read_states(asked, cx);
    }

    fn read_states(&mut self, asked: Asked, cx: &mut Context<Self>) {
        if self.reading_states {
            return;
        }
        self.reading_states = true;
        let task = cx.background_executor().spawn(async move {
            let stopped = asked.grant.as_deref().is_some_and(stop_holds);
            (
                gather(&asked, Depth::Numbers),
                WithoutWindow::now(),
                stopped,
            )
        });
        cx.spawn(async move |this, cx| {
            let (projects, without_window, stopped) = task.await;
            let _ = this.update(cx, |feed, cx| {
                feed.reading_states = false;
                feed.read_once = true;
                feed.without_window = without_window;
                feed.stopped = stopped;
                feed.put(projects);
                cx.notify();
            });
        })
        .detach();
    }

    fn read_details(&mut self, asked: &Asked, cx: &mut Context<Self>) {
        let now = sessions::unix_now();
        // `abs_diff`: a clock set back must not stop the looks.
        let due = self
            .details_at
            .is_none_or(|at| now.abs_diff(at) >= COPY_EVERY);
        let in_view = now.abs_diff(self.drawn_at.get()) <= IN_VIEW;
        if !in_view || self.reading_details || !due {
            return;
        }
        self.reading_details = true;
        let asked = asked.clone();
        let task = cx.background_executor().spawn(async move {
            let projects = gather(&asked, Depth::Whole);
            let tasks = projects.into_iter().flat_map(|p| p.tasks);
            tasks.map(Details::of).collect::<HashMap<_, _>>()
        });
        cx.spawn(async move |this, cx| {
            let details = task.await;
            let _ = this.update(cx, |feed, _| {
                feed.reading_details = false;
                // From the end of the look: a slow one is not followed by the next at once.
                feed.details_at = Some(sessions::unix_now());
                feed.details = Arc::new(details);
            });
        })
        .detach();
    }

    fn put(&mut self, mut projects: Vec<Project>) {
        for t in projects.iter_mut().flat_map(|p| &mut p.tasks) {
            fill(t, self.details.get(&t.key));
        }
        self.overview = Arc::new(Overview::build(this_computer(), projects));
    }
}

/// Puts the details last read into `t`, whose state is newer.
fn fill(t: &mut Task, details: Option<&Details>) {
    match details {
        Some(d) => {
            t.last_message = t.last_message.take().or_else(|| d.last_message.clone());
            t.copy = d.copy.clone();
            t.changes = d.changes.clone();
            t.checks = d.checks.clone();
            t.cost = d.cost.clone();
        }
        // Claude Code in a terminal has no start and its reasons already.
        None if t.key.started_at == 0 => {}
        None => {
            t.changes = Known::Not(NOT_READ.into());
            t.checks = Known::Not(NOT_READ.into());
            t.cost = Known::Not(NOT_READ.into());
        }
    }
}

fn this_computer() -> Vec<Computer> {
    vec![Computer {
        id: ComputerId::This,
        name: t!("overview-this-computer"),
        link: Link::Live,
    }]
}

/// Whether the emergency stop beside the `grant` file is set.
fn stop_holds(grant: &Path) -> bool {
    agent_stop::refusal(&agent_stop::files(grant).0).is_some()
}

/// Every project of this computer that may be listed (behaviour 2), each once by its canonical
/// root. Nothing is started for them (behaviour 3). Reads the disk, and Git for
/// [`Depth::Whole`]: only in the background.
fn gather(asked: &Asked, depth: Depth) -> Vec<Project> {
    let mask = |text: &str| ferris_idea_ai::context::mask_secrets(text).0;
    let say = Say {
        now: sessions::unix_now(),
        offset: asked.offset,
        mask: &mask,
    };
    let canonical = |all: Vec<PathBuf>| -> BTreeSet<PathBuf> {
        all.iter().map(|p| canonical_root(p)).collect()
    };
    let windows = canonical(asked.windows.clone());
    let listed = asked.grant.as_deref().map(|g| {
        let file = cockpit_settings::cockpit_file(g);
        cockpit_settings::load_portfolio(&file)
    });
    let portfolio = canonical(listed.unwrap_or_default());
    let history = asked.grant.as_deref().map(session_history::history_dir);
    let mut held: BTreeMap<PathBuf, _> = sessions::known().into_iter().collect();
    let roots: BTreeSet<PathBuf> = windows
        .iter()
        .chain(&portfolio)
        .chain(held.keys())
        .cloned()
        .collect();
    roots
        .into_iter()
        .map(|root| {
            // Let go of after its project: a registry holds the agents of a closing window.
            let registry = held.remove(&root);
            let list = registry.as_ref().map(|r| r.sessions()).unwrap_or_default();
            let place = Place {
                name: root.file_name().map_or_else(
                    || root.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                ),
                window: windows.contains(&root),
                portfolio: portfolio.contains(&root),
                // The records are read with the details only.
                history: history.as_deref().filter(|_| depth == Depth::Whole),
                key: ProjectKey {
                    computer: ComputerId::This,
                    root,
                },
            };
            local::project(place, registry.as_deref(), &list, depth, &say)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ferris_idea_core::overview::State;

    use super::*;

    fn task(session: &str, started_at: u64) -> Task {
        let known = || "as read with the states".to_owned();
        Task {
            key: TaskKey {
                project: ProjectKey {
                    computer: ComputerId::This,
                    root: "/w/shop".into(),
                },
                session: session.into(),
                started_at,
            },
            agent: "fake".into(),
            agent_name: "Fake".into(),
            title: None,
            state: State::Working,
            since: 10,
            sentence: String::new(),
            last_message: Some("editing a.rs".into()),
            copy: WorkingCopy::ProjectFolder,
            changes: Known::Not(known()),
            checks: Known::Not(known()),
            cost: Known::Not(known()),
            requests: Vec::new(),
            runs: true,
        }
    }

    /// SPEC-0392 behaviours 5 and 8: what was read apart is joined to the newer state; before the
    /// first look the row says that nothing was read, never a zero.
    #[test]
    fn details_join_the_newer_state() {
        let mut fresh = task("a", 5);
        fill(&mut fresh, None);
        assert_eq!(fresh.changes, Known::Not(NOT_READ.into()));
        assert_eq!(fresh.cost, Known::Not(NOT_READ.into()));

        let mut read = task("a", 5);
        read.checks = Known::Is(Checks::NotRun);
        read.last_message = Some("older".into());
        let (key, details) = Details::of(read);
        assert_eq!(key, fresh.key);
        fill(&mut fresh, Some(&details));
        assert_eq!(fresh.checks, Known::Is(Checks::NotRun));
        assert_eq!(fresh.last_message.as_deref(), Some("editing a.rs"));
        assert_eq!(fresh.state, State::Working);

        // A session in the terminal keeps its own reason.
        let mut terminal = task("t", 0);
        fill(&mut terminal, None);
        assert_eq!(
            terminal.changes,
            Known::Not("as read with the states".into())
        );
    }
}
