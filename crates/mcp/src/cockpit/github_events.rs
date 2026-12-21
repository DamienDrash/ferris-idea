//! The scheduler's GitHub event sources (`SPEC-0342` v7 behaviour 30): failed CI runs and new
//! comments on pull requests of the repository the cockpit is connected to (`SPEC-0351` v2
//! behaviour 15). GitHub is asked only while an enabled event task with the `http` right waits for
//! such an event and the workspace grants `http`, at most every [`EVERY`], over the cockpit's
//! connection with the token read from the keychain for each request; the token never enters an
//! event, a file or a log. The first answer is the baseline: only what is new after it is reported.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ferris_idea_core::Grant;
use ferris_idea_core::cockpit_settings::{self, GitHub};
use ferris_idea_core::scheduler::{
    Event, EventKind, EventSource, Trigger, load_schedule, schedule_files,
};
use serde_json::Value;

/// Least time between two questions to GitHub.
pub const EVERY: Duration = Duration::from_secs(300);
/// Characters of a comment in an event's data.
pub const COMMENT_SHOWN: usize = 300;
/// Ids remembered per kind; GitHub's ids grow, so the smallest go first.
const REMEMBERED: usize = 500;
/// The failed runs asked for (newest first), one list per conclusion: GitHub's `status` filter
/// takes one value, so `timed_out` runs are not among those of `failure`.
pub const RUNS: [&str; 2] = [
    "actions/runs?status=failure&per_page=30",
    "actions/runs?status=timed_out&per_page=30",
];
/// The comments on issues and pull requests asked for (newest first).
pub const COMMENTS: &str = "issues/comments?sort=created&direction=desc&per_page=50";

/// Asks GitHub for `path` below `/repos/<owner>/<name>` of the connection; the answer's text.
pub type Fetch = Box<dyn FnMut(&GitHub, &str) -> Result<String, String> + Send>;

/// The `ci_failed` and `pr_comment` source of one workspace (behaviour 30).
pub struct GitHubEvents {
    grant_file: PathBuf,
    root: PathBuf,
    fetch: Fetch,
    every: Duration,
    last: Option<Instant>,
    runs: Option<BTreeSet<u64>>,
    comments: Option<BTreeSet<u64>>,
}

impl GitHubEvents {
    /// The source of the workspace `root` whose settings lie beside `grant_file`, asking GitHub.
    pub fn new(grant_file: impl Into<PathBuf>, root: impl Into<PathBuf>) -> Self {
        Self::with_fetch(grant_file, root, Box::new(super::github::get), EVERY)
    }

    /// The source with `fetch` in place of GitHub, at most every `every`.
    pub fn with_fetch(
        grant_file: impl Into<PathBuf>,
        root: impl Into<PathBuf>,
        fetch: Fetch,
        every: Duration,
    ) -> Self {
        Self {
            grant_file: grant_file.into(),
            root: root.into(),
            fetch,
            every,
            last: None,
            runs: None,
            comments: None,
        }
    }

    /// Whether an enabled event task with the `http` right waits for `ci_failed` and for
    /// `pr_comment`; neither while the schedule is off or the workspace does not grant `http`.
    fn wanted(&self) -> (bool, bool) {
        let loaded = load_schedule(&schedule_files(&self.grant_file).0, &self.root);
        let grants = ferris_idea_core::load_agent_permissions(&self.grant_file, &self.root).allow;
        if !loaded.schedule.enabled || !grants.contains(&Grant::Http) {
            return (false, false);
        }
        let mut wanted = (false, false);
        for task in loaded
            .schedule
            .task
            .iter()
            .filter(|t| t.enabled && t.rights.contains(&Grant::Http))
        {
            match task.trigger {
                Trigger::Event {
                    kind: EventKind::CiFailed,
                    ..
                } => wanted.0 = true,
                Trigger::Event {
                    kind: EventKind::PrComment,
                    ..
                } => wanted.1 = true,
                _ => {}
            }
        }
        wanted
    }
}

impl GitHubEvents {
    /// The failed and the timed-out runs together, newest first; an error when either list
    /// cannot be had, so no run is taken into the baseline without the other.
    fn failed(&mut self, github: &GitHub) -> Result<Vec<(u64, Event)>, String> {
        let mut found = Vec::new();
        for path in RUNS {
            found.extend((self.fetch)(github, path).and_then(|t| failed_runs(&t))?);
        }
        found.sort_by_key(|f| std::cmp::Reverse(f.0));
        found.dedup_by_key(|f| f.0);
        Ok(found)
    }
}

impl EventSource for GitHubEvents {
    fn poll(&mut self) -> Vec<Event> {
        let (runs, comments) = self.wanted();
        if !(runs || comments) || self.last.is_some_and(|t| t.elapsed() < self.every) {
            return Vec::new();
        }
        let (saved, _) = cockpit_settings::load(
            &cockpit_settings::cockpit_file(&self.grant_file),
            &self.root,
        );
        let Some(github) = saved.github.filter(|g| g.check().is_ok()) else {
            return Vec::new();
        };
        self.last = Some(Instant::now());
        let mut out = Vec::new();
        // An answer GitHub could not give or that is not understood is asked again next time; it
        // is no event.
        if runs && let Ok(found) = self.failed(&github) {
            out.extend(news(&mut self.runs, found));
        }
        if comments && let Ok(found) = (self.fetch)(&github, COMMENTS).and_then(|t| pr_comments(&t))
        {
            out.extend(news(&mut self.comments, found));
        }
        out
    }
}

/// The events of `found` (newest first) whose ids `seen` does not hold, oldest first; none on
/// the first answer, which is the baseline.
fn news(seen: &mut Option<BTreeSet<u64>>, found: Vec<(u64, Event)>) -> Vec<Event> {
    let first = seen.is_none();
    let ids = seen.get_or_insert_with(BTreeSet::new);
    let mut out = Vec::new();
    for (id, event) in found.into_iter().rev() {
        if ids.insert(id) && !first {
            out.push(event);
        }
    }
    while ids.len() > REMEMBERED {
        ids.pop_first();
    }
    out
}

fn text(v: &Value, pointer: &str, max: usize) -> String {
    v.pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect()
}

/// The failed runs of an `actions/runs` answer: subject the branch, data the workflow, its run
/// number and address.
pub fn failed_runs(answer: &str) -> Result<Vec<(u64, Event)>, String> {
    let v: Value = serde_json::from_str(answer).map_err(|e| format!("no JSON: {e}"))?;
    let runs = v["workflow_runs"]
        .as_array()
        .ok_or("no `workflow_runs` in GitHub's answer")?;
    Ok(runs
        .iter()
        .filter(|r| matches!(r["conclusion"].as_str(), Some("failure" | "timed_out")))
        .filter_map(|r| {
            let id = r["id"].as_u64()?;
            let url = text(r, "/html_url", 300);
            let url = if url.starts_with("https://github.com/") {
                format!(": {url}")
            } else {
                String::new()
            };
            Some((
                id,
                Event {
                    kind: EventKind::CiFailed,
                    subject: text(r, "/head_branch", 200),
                    data: format!(
                        "{} #{} failed{url}",
                        text(r, "/name", 100),
                        r["run_number"].as_u64().unwrap_or_default()
                    ),
                },
            ))
        })
        .collect())
}

/// The comments on pull requests of an `issues/comments` answer: subject `#<number>`, data the
/// author and the start of the comment (untrusted).
pub fn pr_comments(answer: &str) -> Result<Vec<(u64, Event)>, String> {
    let v: Value = serde_json::from_str(answer).map_err(|e| format!("no JSON: {e}"))?;
    let items = v
        .as_array()
        .ok_or("no list of comments in GitHub's answer")?;
    Ok(items
        .iter()
        .filter(|c| c["html_url"].as_str().is_some_and(|u| u.contains("/pull/")))
        .filter_map(|c| {
            let id = c["id"].as_u64()?;
            let number: u64 = c["issue_url"].as_str()?.rsplit('/').next()?.parse().ok()?;
            let body: String = c["body"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .map(|ch| if ch.is_control() { ' ' } else { ch })
                .take(COMMENT_SHOWN)
                .collect();
            Some((
                id,
                Event {
                    kind: EventKind::PrComment,
                    subject: format!("#{number}"),
                    data: format!("{}: {body}", text(c, "/user/login", 100)),
                },
            ))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};

    use ferris_idea_core::cockpit_settings::{CockpitSettings, cockpit_file, save};
    use ferris_idea_core::scheduler::{Schedule, TaskDef, save_schedule};

    use super::*;

    fn task(id: &str, kind: EventKind, http: bool) -> TaskDef {
        TaskDef {
            id: id.into(),
            prompt: "Look at it.".into(),
            trigger: Trigger::Event { kind, filter: None },
            priority: 5,
            after: Vec::new(),
            resources: Vec::new(),
            budget_cents: 100,
            max_minutes: 30,
            unmetered: false,
            rights: if http {
                BTreeSet::from([Grant::Http])
            } else {
                BTreeSet::new()
            },
            agent: None,
            enabled: true,
            created_by: "user".into(),
            created_at: 0,
        }
    }

    fn run(id: u64, conclusion: &str) -> Value {
        serde_json::json!({"id": id, "name": "CI", "run_number": id, "head_branch": "main",
            "conclusion": conclusion, "html_url": format!("https://github.com/o/r/actions/runs/{id}")})
    }

    fn comment(id: u64, kind: &str) -> Value {
        serde_json::json!({"id": id, "user": {"login": "ana"}, "body": "Please\nlook",
            "html_url": format!("https://github.com/o/r/{kind}/7#issuecomment-{id}"),
            "issue_url": "https://api.github.com/repos/o/r/issues/7"})
    }

    /// `SPEC-0342` AK-15.
    #[test]
    fn github_is_asked_only_for_an_http_task_and_reports_what_is_new() {
        let base = std::env::temp_dir().join(format!("ferris-idea-ghev-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, settings) = (base.join("ws"), base.join("settings"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&settings).unwrap();
        let grant = settings.join(ferris_idea_core::GRANT_FILE);
        let schedule = |tasks: Vec<TaskDef>| {
            let s = Schedule {
                enabled: true,
                task: tasks,
                ..Schedule::default()
            };
            save_schedule(&schedule_files(&grant).0, &root, &s).unwrap();
        };
        let runs = Arc::new(Mutex::new(vec![run(1, "failure")]));
        let comments = Arc::new(Mutex::new(vec![comment(10, "pull")]));
        let asked = Arc::new(Mutex::new(Vec::<String>::new()));
        let (r, c, a) = (runs.clone(), comments.clone(), asked.clone());
        let fetch: Fetch = Box::new(move |github, path| {
            assert_eq!(github.repository, "o/r");
            a.lock().unwrap().push(path.to_owned());
            Ok(
                if let Some(status) = path.strip_prefix("actions/runs?status=") {
                    // GitHub's `status` filter: only the runs of that one conclusion.
                    let status = status.split('&').next().unwrap_or_default();
                    let runs: Vec<Value> = r
                        .lock()
                        .unwrap()
                        .iter()
                        .filter(|run| run["conclusion"] == status)
                        .cloned()
                        .collect();
                    serde_json::json!({"workflow_runs": runs}).to_string()
                } else {
                    Value::Array(c.lock().unwrap().clone()).to_string()
                },
            )
        });
        let mut source = GitHubEvents::with_fetch(&grant, &root, fetch, Duration::ZERO);

        // A task waits for CI, but without its `http` right, the grant and the connection
        // GitHub is never asked.
        schedule(vec![task("ci", EventKind::CiFailed, false)]);
        assert!(source.poll().is_empty());
        schedule(vec![task("ci", EventKind::CiFailed, true)]);
        assert!(source.poll().is_empty());
        ferris_idea_core::add_grant(&grant, &root, Grant::Http).unwrap();
        assert!(source.poll().is_empty());
        assert!(asked.lock().unwrap().is_empty());

        let github = GitHub {
            repository: "o/r".into(),
            keychain_entry: "github".into(),
        };
        let connected = CockpitSettings {
            github: Some(github),
            ..CockpitSettings::default()
        };
        save(&cockpit_file(&grant), &root, &connected).unwrap();
        // The baseline; then only the new failed run, once; comments are not asked for.
        assert!(source.poll().is_empty());
        runs.lock()
            .unwrap()
            .splice(0..0, [run(3, "failure"), run(2, "success")]);
        let events = source.poll();
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(
            (
                events[0].kind,
                events[0].subject.as_str(),
                events[0].data.as_str()
            ),
            (
                EventKind::CiFailed,
                "main",
                "CI #3 failed: https://github.com/o/r/actions/runs/3"
            )
        );
        assert!(source.poll().is_empty());
        assert!(
            asked
                .lock()
                .unwrap()
                .iter()
                .all(|p| RUNS.contains(&p.as_str()))
        );

        // A run that timed out is a failed run too.
        runs.lock().unwrap().insert(0, run(4, "timed_out"));
        let events = source.poll();
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(
            (events[0].kind, events[0].data.as_str()),
            (
                EventKind::CiFailed,
                "CI #4 failed: https://github.com/o/r/actions/runs/4"
            )
        );

        // A `pr_comment` task adds the comments of pull requests, not those of issues.
        schedule(vec![
            task("ci", EventKind::CiFailed, true),
            task("pr", EventKind::PrComment, true),
        ]);
        assert!(source.poll().is_empty());
        comments
            .lock()
            .unwrap()
            .splice(0..0, [comment(12, "issues"), comment(11, "pull")]);
        let events = source.poll();
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(
            (
                events[0].kind,
                events[0].subject.as_str(),
                events[0].data.as_str()
            ),
            (EventKind::PrComment, "#7", "ana: Please look")
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
