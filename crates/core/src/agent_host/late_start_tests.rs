//! `SPEC-0393` AK-2 and AK-4 for an agent whose start is still under way when its project's window
//! closes, the program quits, or the agents are stopped or switched off: the start ends what it
//! started, says nothing to it, and nobody waits for it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use super::adapter::AdapterSettings;
use super::adapter::tests::fake;
use super::ending::{self, Grace};
use super::{AgentHost, lock, plan, starting, test_folder};
use crate::agent_stop;

/// How far a start is when the test holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    /// Everything is prepared; no process exists.
    NoProcess,
    /// The process runs; it is in no list.
    Unlisted,
}

pub(super) type AtStage = Arc<dyn Fn(Stage) + Send + Sync>;

const LIMIT: Duration = Duration::from_secs(20);
/// Set in a process of its own: the stage, the mark and the folder.
const CHILD: &str = "FERRIS_IDEA_TEST_LATE_START";

/// A number in the command lines of one test's agent and its program, and of nothing else; short enough
/// for `sleep`, which refuses longer ones.
fn mark() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(10);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("7{:06}{n:02}", std::process::id())
}

fn running(mark: &str) -> usize {
    let out = std::process::Command::new("/bin/ps")
        .args(["-A", "-ww", "-o", "stat=,args="])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.contains(mark) && !l.trim_start().starts_with('Z'))
        .count()
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + LIMIT;
    while !done() {
        assert!(Instant::now() < end, "timed out waiting until {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn gone(mark: &str) {
    until("nothing of the agent runs", || running(mark) == 0);
}

/// What was said to the agent of [`start`].
fn heard(root: &Path) -> String {
    std::fs::read_to_string(root.join("heard.txt")).unwrap_or_default()
}

/// The host of a project, referred to for the life of the process as after the AI Chat was used.
fn project(name: &str) -> (PathBuf, Arc<AgentHost>) {
    let root = test_folder(name).canonicalize().unwrap();
    crate::ai_sessions::shared(&root);
    let host = super::shared(&root);
    host.unconfined_where_no_sandbox();
    (root, host)
}

/// Starts an agent that has a program of its own, notes what it hears and never answers.
fn start(host: &AgentHost, root: &Path, mark: &str) -> Result<String, String> {
    let mut d = fake(AdapterSettings::default());
    d.args = vec![
        "-c".into(),
        format!(
            "/bin/sleep {mark} & while IFS= read -r line; do echo \"$line\" >> heard.txt; done"
        ),
    ];
    let plan = plan(&d, root, |n| std::env::var_os(n)).unwrap();
    host.start(&d, plan, 4)
}

/// A start held at a stage.
struct Held {
    go: mpsc::Sender<()>,
    start: std::thread::JoinHandle<Result<String, String>>,
}

impl Held {
    fn at(stage: Stage, host: &Arc<AgentHost>, root: &Path, mark: &str) -> Self {
        let (reached, there) = mpsc::channel();
        let (go, may_go) = mpsc::channel::<()>();
        let may_go = Mutex::new(may_go);
        *lock(&host.at_stage) = Some(Arc::new(move |now| {
            if now == stage {
                let _ = reached.send(());
                let _ = lock(&may_go).recv_timeout(LIMIT);
            }
        }));
        let start = std::thread::spawn({
            let (host, root, mark) = (host.clone(), root.to_path_buf(), mark.to_owned());
            move || start(&host, &root, &mark)
        });
        there.recv_timeout(LIMIT).unwrap();
        *lock(&host.at_stage) = None;
        if stage == Stage::Unlisted {
            until("the agent's program runs", || running(mark) >= 2);
        } else {
            assert_eq!(running(mark), 0);
        }
        Self { go, start }
    }

    fn goes_on(self) -> Result<String, String> {
        self.go.send(()).unwrap();
        self.start.join().unwrap()
    }
}

/// Ends the project's agents and its folder at the end of a test.
fn clean(root: &Path) {
    ending::end_agents_of(root).join().unwrap();
    let _ = std::fs::remove_dir_all(root);
}

fn closes_at(stage: Stage) {
    let (root, host) = project("ferris-idea-late-close");
    let mark = mark();
    let held = Held::at(stage, &host, &root, &mark);
    // Answers while the start is still held: the window does not wait for it.
    ending::end_agents_of(&root).join().unwrap();
    let started = held.goes_on();
    gone(&mark);
    assert_eq!(heard(&root), "", "nothing was said to it");
    assert!(started.unwrap_err().contains("window was closed"));
    let why = start(&host, &root, &mark).unwrap_err();
    assert!(why.contains("window was closed"), "{why}");

    // The project opened again takes a new agent.
    starting::project_opened(&root);
    start(&host, &root, &mark).unwrap();
    until("the new agent is spoken to", || !heard(&root).is_empty());
    clean(&root);
    gone(&mark);
}

#[test]
fn a_window_that_closes_before_the_process_exists_gets_no_agent() {
    closes_at(Stage::NoProcess);
}

#[test]
fn a_window_that_closes_before_the_agent_is_listed_leaves_none() {
    closes_at(Stage::Unlisted);
}

/// Closed without a question, since no agent was at work: the start under way ends, an agent that
/// was there stays.
#[test]
fn a_start_nobody_was_asked_about_ends() {
    use crate::agent_keeper::{AtClose, kept, window_closed, window_opened};
    for stage in [Stage::NoProcess, Stage::Unlisted] {
        let (root, host) = project("ferris-idea-late-unasked");
        let (there, late) = (mark(), mark());
        let id = start(&host, &root, &there).unwrap();
        let held = Held::at(stage, &host, &root, &late);
        window_closed(&root, AtClose::KeepWaiting);
        let started = held.goes_on();
        gone(&late);
        assert!(started.unwrap_err().contains("window was closed"));
        // The late one was listed before it was ended, and its end is noted after its process is gone:
        // the list is waited for and not read at once.
        let ids = || -> Vec<String> {
            let at_root = kept().into_iter().find(|k| k.root == root);
            let agents = at_root.map(|k| k.agents).unwrap_or_default();
            agents.into_iter().map(|a| a.id).collect()
        };
        until("the late one is noted as ended", || ids().len() < 2);
        assert_eq!(ids(), [id.as_str()]);
        assert!(running(&there) > 0);
        window_opened(&root);
        assert!(!host.snapshot(&id).unwrap().exited);
        clean(&root);
        gone(&there);
    }
}

/// The start belongs to the window that closed, not to the project opened again meanwhile.
#[test]
fn a_start_from_before_does_not_go_on_in_the_project_opened_again() {
    for stage in [Stage::NoProcess, Stage::Unlisted] {
        let (root, host) = project("ferris-idea-late-again");
        let mark = mark();
        let held = Held::at(stage, &host, &root, &mark);
        ending::end_agents_of(&root).join().unwrap();
        starting::project_opened(&root);
        let started = held.goes_on();
        gone(&mark);
        assert!(started.unwrap_err().contains("window was closed"));
        clean(&root);
    }
}

/// Use AI features switched off, and Stop All Agents.
#[test]
fn a_start_under_way_ends_when_the_agents_are_switched_off_or_stopped() {
    for stage in [Stage::NoProcess, Stage::Unlisted] {
        for all in [false, true] {
            let (root, host) = project("ferris-idea-late-off");
            let settings = test_folder("ferris-idea-late-off-settings");
            let grant = settings.join(crate::GRANT_FILE);
            host.watch_stop(agent_stop::files(&grant).0);
            let mark = mark();
            let held = Held::at(stage, &host, &root, &mark);
            if all {
                agent_stop::set(&grant, "window", 1_795_000_000).unwrap();
            } else {
                assert_eq!(host.set_ai_features(false), Vec::<String>::new());
            }
            let started = held.goes_on();
            gone(&mark);
            assert_eq!(heard(&root), "", "nothing was said to it");
            let why = started.unwrap_err();
            let expected = if all {
                "emergency_stop: "
            } else {
                super::AI_OFF
            };
            assert!(why.starts_with(expected), "{why}");
            clean(&root);
            let _ = std::fs::remove_dir_all(&settings);
        }
    }
}

/// While it has not answered the first message it is listed already: Stop and a closing window
/// end it as any other, and it hears nothing more.
#[test]
fn an_agent_that_has_not_answered_yet_ends_by_stop_and_with_its_window() {
    for close in [false, true] {
        let (root, host) = project("ferris-idea-late-hand");
        let mark = mark();
        let id = start(&host, &root, &mark).unwrap();
        until("it is spoken to", || !heard(&root).is_empty());
        assert!(!host.snapshot(&id).unwrap().session_ready);
        if close {
            ending::end_agents_of(&root).join().unwrap();
        } else {
            assert!(host.stop(&id).unwrap().exited);
        }
        gone(&mark);
        assert_eq!(heard(&root).lines().count(), 1, "{}", heard(&root));
        clean(&root);
    }
}

/// Quits in a process of its own while a start is at `stage`; `None`: it waits for the first answer.
fn quits_at(stage: Option<Stage>) {
    let root = test_folder("ferris-idea-late-quit");
    let mark = mark();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "agent_host::late_start_tests::quit_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, format!("{stage:?} {mark} {}", root.display()))
        .output()
        .unwrap();
    let said = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // The program is gone: whatever still runs, nobody ends any more.
    let left = running(&mark);
    let lines = heard(&root).lines().count();
    let _ = std::fs::remove_dir_all(&root);
    assert!(said.contains("child quits"), "{said}");
    assert_eq!(left, 0, "outlived the program: {said}");
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert_eq!(lines, usize::from(stage.is_none()), "{said}");
}

#[test]
fn quit_child() {
    let Ok(told) = std::env::var(CHILD) else {
        return;
    };
    let mut told = told.splitn(3, ' ');
    let (stage, mark, root) = (
        told.next().unwrap(),
        told.next().unwrap(),
        Path::new(told.next().unwrap()).canonicalize().unwrap(),
    );
    ending::agents_end_with_this_process();
    let host = super::shared(&root);
    host.unconfined_where_no_sandbox();
    let begun = Instant::now();
    match stage {
        "None" => {
            start(&host, &root, mark).unwrap();
            until("it is spoken to", || !heard(&root).is_empty());
            println!("child quits");
            ending::end_all_agents(Grace::QUIT);
        }
        "Some(NoProcess)" => {
            let held = Held::at(Stage::NoProcess, &host, &root, mark);
            println!("child quits");
            // Returns while the start is held: there is nothing yet to wait for.
            ending::end_all_agents(Grace::QUIT);
            assert!(held.goes_on().unwrap_err().contains("is quitting"));
        }
        _ => {
            let held = Held::at(Stage::Unlisted, &host, &root, mark);
            println!("child quits");
            let release = held.go.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                let _ = release.send(());
            });
            ending::end_all_agents(Grace::QUIT);
        }
    }
    assert!(begun.elapsed() < LIMIT, "{:?}", begun.elapsed());
    std::process::exit(0);
}

#[test]
fn a_quit_before_the_process_exists_gets_no_agent() {
    quits_at(Some(Stage::NoProcess));
}

#[test]
fn a_quit_before_the_agent_is_listed_leaves_none() {
    quits_at(Some(Stage::Unlisted));
}

#[test]
fn a_quit_while_the_agent_has_not_answered_yet_leaves_none() {
    quits_at(None);
}
