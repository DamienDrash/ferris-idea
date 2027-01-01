use super::*;
use crate::agent_turns;
use crate::agent_worktree::{self, queue};
use crate::ai_sessions::{Observed, Track};
use crate::session_history::{Event, Line};

const NOW: u64 = 1_000_000;

struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-overview-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir.canonicalize().unwrap())
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn say(mask: &dyn Fn(&str) -> String) -> Say<'_> {
    Say {
        now: NOW,
        offset: 0,
        mask,
    }
}

fn session(id: &str, status: Status) -> Session {
    Session {
        id: id.into(),
        kind: Kind::Agent,
        name: "Codex".into(),
        subject: "Codex".into(),
        title: Some("Fix the login".into()),
        status,
        since: 100,
        step: None,
        step_since: None,
        needs_you: status.needs_you(),
        unseen: false,
        problem: None,
        approval: String::new(),
        turns: 1,
        mode: None,
        model: None,
        model_source: "agent_list",
        queue_length: 0,
        queue_paused: false,
    }
}

fn facts() -> Facts {
    Facts {
        agent: "codex".into(),
        started_at: 90,
        last_message: None,
        copy: WorkingCopy::ProjectFolder,
        changes: Known::Is(Changes::default()),
        checks: Known::Is(Checks::NotRun),
        cost: Known::Is(Cost::default()),
        requests: Vec::new(),
        runs: true,
    }
}

fn key(root: &str) -> ProjectKey {
    ProjectKey {
        computer: ComputerId::This,
        root: root.into(),
    }
}

fn task(project: &ProjectKey, s: &Session) -> Task {
    Task::of(project, s, facts(), &say(&str::to_owned)).unwrap()
}

fn project(key: ProjectKey, tasks: Vec<Task>) -> Project {
    Project {
        name: key.root.file_name().unwrap().to_string_lossy().into_owned(),
        key,
        window: false,
        portfolio: false,
        trust: Trust::Trusted,
        tasks,
        not_shown: None,
    }
}

fn computer(id: ComputerId, name: &str, link: Link) -> Computer {
    Computer {
        id,
        name: name.into(),
        link,
    }
}

fn this() -> Computer {
    computer(ComputerId::This, "This computer", Link::Live)
}

fn names(o: &Overview) -> Vec<&str> {
    o.projects.iter().map(|r| r.project.name.as_str()).collect()
}

// SPEC-0392/AK-1: each status has its state, the project the most urgent one.
#[test]
fn ak1_states_and_the_most_urgent_one() {
    let of = |status, unseen, needs_you| {
        State::of(&Session {
            unseen,
            needs_you,
            ..session("s", status)
        })
    };
    // From the most urgent to the least.
    let states = [
        of(Status::NeedsApproval, false, true),
        of(Status::NeedsInput, false, true),
        of(Status::SignInNeeded, false, true),
        of(Status::Error, false, true),
        of(Status::NoSignOfLife, false, false),
        State::Interrupted { resumable: true },
        of(Status::Ready, true, false),
        of(Status::Working, true, false),
        of(Status::Ready, false, false),
        of(Status::Done, false, false),
        of(Status::Stopped, true, false),
        of(Status::Error, false, false),
    ];
    let words: Vec<&str> = states.iter().map(|s| s.word()).collect();
    assert_eq!(
        words.join(", "),
        "Needs approval, Needs input, Sign-in needed, Error, No sign of life, Interrupted, \
         Finished, not looked at, Working, Ready, Done, Stopped, Error"
    );
    assert_eq!(of(Status::Done, true, false), State::FinishedUnseen);
    for (i, s) in states.iter().enumerate() {
        assert_eq!(s.waits(), i < 4, "{s:?}");
        // The project shows the most urgent state of its tasks, wherever that task stands.
        let k = key("/p");
        let tasks: Vec<Task> = states[i..]
            .iter()
            .rev()
            .enumerate()
            .map(|(n, state)| Task {
                state: *state,
                ..task(&k, &session(&format!("s-{n}"), Status::Ready))
            })
            .collect();
        let mut p = project(k, tasks);
        p.window = true;
        let o = Overview::build(vec![this()], vec![p]);
        assert_eq!(o.projects[0].state, Some(*s));
    }
}

// SPEC-0392/AK-1: a finished turn is "Finished, not looked at" until the session was shown.
#[test]
fn ak1_finished_until_it_was_shown() {
    let look = |t: &mut Track, turns, base| {
        let o = Observed {
            base: Some(base),
            turns,
            ..Observed::default()
        };
        let (status, _) = t.observe(&o, NOW, 30);
        State::of(&Session {
            unseen: t.unseen,
            ..session("codex-1", status)
        })
    };
    let mut t = Track::default();
    assert_eq!(look(&mut t, 0, Status::Working), State::Working);
    assert_eq!(look(&mut t, 1, Status::Ready), State::FinishedUnseen);
    // The list alone, one more look, does not end it.
    assert_eq!(look(&mut t, 1, Status::Ready), State::FinishedUnseen);
    t.unseen = false;
    assert_eq!(look(&mut t, 1, Status::Ready), State::Ready);
}

// SPEC-0392/AK-1: the numbers, and a dismissed Error that waits for nobody.
#[test]
fn ak1_numbers_and_waiting() {
    let (a, b) = (key("/a"), key("/b"));
    let at = |k: &ProjectKey, id: &str, status, since, needs_you| {
        task(
            k,
            &Session {
                since,
                needs_you,
                ..session(id, status)
            },
        )
    };
    let o = Overview::build(
        vec![this()],
        vec![
            project(
                a.clone(),
                vec![
                    at(&a, "one", Status::NeedsInput, 300, true),
                    at(&a, "two", Status::Error, 50, false),
                    at(&a, "three", Status::NoSignOfLife, 10, false),
                ],
            ),
            project(
                b.clone(),
                vec![
                    at(&b, "four", Status::NeedsApproval, 400, true),
                    at(&b, "five", Status::NeedsApproval, 200, true),
                    at(&b, "six", Status::Working, 20, false),
                ],
            ),
        ],
    );
    assert_eq!((o.now.waiting, o.now.running), (3, 2));
    // Across projects, the longest wait first, so a new one comes last.
    let waiting: Vec<&str> = o
        .waiting
        .iter()
        .map(|&(p, t)| o.projects[p].project.tasks[t].key.session.as_str())
        .collect();
    assert_eq!(waiting, ["five", "one", "four"]);
    assert_eq!(names(&o), ["b", "a"]);
    assert_eq!(o.projects[1].numbers.waiting, 1);
}

// Behaviour 1: chats and sessions of earlier runs are no tasks. Behaviour 11: agent words are one
// line, without control codes, and masked before they are cut.
#[test]
fn a_task_has_the_agents_own_words() {
    let k = key("/p");
    for kind in [Kind::Chat, Kind::ClaudeCodeEarlier] {
        let s = Session {
            kind,
            ..session("x", Status::Ready)
        };
        assert!(Task::of(&k, &s, facts(), &say(&str::to_owned)).is_none());
    }
    let mask = |t: &str| t.replace("SECRET-0123456789", "***");
    let words = |status, step: Option<&str>, message: String| {
        let s = Session {
            step: step.map(str::to_owned),
            ..session("x", status)
        };
        let f = Facts {
            last_message: Some(message),
            ..facts()
        };
        Task::of(&k, &s, f, &say(&mask)).unwrap().last_message
    };
    let long = format!(
        "\n\u{1b}[31mDone{} SECRET-0123456789 end\nmore",
        "x".repeat(108)
    );
    let shown = words(Status::Ready, None, long).unwrap();
    assert!(
        shown.starts_with("Donex") && shown.contains("***"),
        "{shown}"
    );
    assert!(!shown.contains("SECRET") && !shown.contains('\n') && !shown.contains('\u{1b}'));
    assert_eq!(
        words(Status::Working, Some("using a tool"), "old".into()).as_deref(),
        Some("using a tool")
    );
    assert_eq!(words(Status::Working, None, "old".into()), None);
}

// SPEC-0392/AK-2: open, portfolio and projects with a live task are listed, each once.
#[test]
fn ak2_the_listed_projects() {
    let with = |root: &str, state: State| {
        let k = key(root);
        let t = Task {
            state,
            ..task(&k, &session("s", Status::Ready))
        };
        project(k, vec![t])
    };
    let mut open = project(key("/open"), Vec::new());
    open.window = true;
    let mut portfolio = project(key("/portfolio"), Vec::new());
    portfolio.portfolio = true;
    let forgotten = project(
        ProjectKey {
            computer: ComputerId::Paired("gone".into()),
            root: "/other".into(),
        },
        vec![],
    );
    let o = Overview::build(
        vec![this()],
        vec![
            open,
            portfolio,
            Project {
                window: true,
                ..forgotten
            },
            project(key("/empty"), Vec::new()),
            with("/waits", State::NeedsInput),
            with("/silent", State::NoSignOfLife),
            with("/interrupted", State::Interrupted { resumable: false }),
            with("/unseen", State::FinishedUnseen),
            with("/runs", State::Working),
            with("/ready", State::Ready),
            with("/done", State::Done),
            with("/stopped", State::Stopped),
            with("/dismissed", State::ErrorDismissed),
        ],
    );
    let listed = "waits silent interrupted unseen runs open portfolio";
    assert_eq!(names(&o).join(" "), listed);
}

// SPEC-0392/AK-2: a folder named by two paths is one project with the tasks of both.
#[cfg(unix)]
#[test]
fn ak2_two_paths_are_one_project() {
    let dir = Folder::new("paths");
    let real = dir.0.join("real");
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, dir.0.join("link")).unwrap();
    let source = |path: PathBuf, session_id: &str| {
        let k = ProjectKey {
            computer: ComputerId::This,
            root: canonical_root(&path),
        };
        let both = task(&k, &session("both", Status::Working));
        let own = task(&k, &session(session_id, Status::Working));
        project(k, vec![both, own])
    };
    let mut a = source(real.clone(), "a");
    a.window = true;
    let mut b = source(dir.0.join("link/../link"), "b");
    b.portfolio = true;
    b.trust = Trust::SafeMode;
    let o = Overview::build(vec![this()], vec![a, b]);
    assert_eq!(o.projects.len(), 1);
    let p = &o.projects[0].project;
    assert!(p.window && p.portfolio);
    // The stricter answer about trust counts.
    assert_eq!(p.trust, Trust::SafeMode);
    let sessions: Vec<&str> = p.tasks.iter().map(|t| t.key.session.as_str()).collect();
    assert_eq!(sessions, ["a", "b", "both"]);
}

fn git(dir: &Path, args: &[&str]) {
    let done = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(done.status.success(), "{args:?}: {done:?}");
}

/// A repository with one commit, and that commit.
fn repo(dir: &Folder) -> String {
    git(&dir.0, &["init", "-q"]);
    dir.write("main.py", "one\ntwo\n");
    git(&dir.0, &["add", "."]);
    git(&dir.0, &["commit", "-q", "-m", "one"]);
    agent_worktree::head(&dir.0).unwrap()
}

// SPEC-0392/AK-4: an own working copy has Git's numbers since it was made.
#[test]
fn ak4_a_working_copy_has_the_numbers_of_git() {
    let dir = Folder::new("copy");
    let base = repo(&dir);
    dir.write("main.py", "one\nthree\nfour\n");
    dir.write("bin", "\0\u{1}");
    git(&dir.0, &["add", "."]);
    git(&dir.0, &["commit", "-q", "-m", "two"]);
    dir.write("main.py", "one\nthree\nfour\nfive\n");
    dir.write("new.py", "x\n");
    let look = read_copy_trusted(&dir.0, Some(&base));
    assert_eq!(
        look.changes,
        Known::Is(Changes {
            files: 3,
            added: 3,
            removed: 1,
            without_lines: 2,
            commits: Some(1),
            since_turn: None,
            incomplete: false,
        })
    );
    assert_eq!(look.state.is().unwrap().changed, 2);
    // What Git cannot tell is not a zero.
    assert!(matches!(
        read_copy_trusted(&dir.0, None).changes,
        Known::Not(_)
    ));
    let none = Folder::new("no-repo");
    let look = read_copy_trusted(&none.0, Some(&base));
    assert_eq!(look.changes, Known::Not("Git could not tell".into()));
    assert!(look.state.is().is_none());
}

fn read_copy_trusted(dir: &Path, base: Option<&str>) -> sources::CopyLook {
    sources::read_copy(Trust::Trusted, dir, base)
}

// SPEC-0392/AK-4: in the project folder the numbers are the turns' sums, without the person's.
#[test]
fn ak4_the_project_folder_has_the_sums_of_the_turns() {
    let dir = Folder::new("turns");
    dir.write("a.txt", "one\n");
    let turn = |n: u64, act: &dyn Fn()| {
        let before = agent_turns::snapshot(&dir.0);
        act();
        agent_turns::compare(&dir.0, &before, n, "prompt")
    };
    let first = turn(1, &|| dir.write("a.txt", "one\ntwo\n"));
    // The person's own change between two turns.
    dir.write("person.txt", "mine\n");
    dir.write("a.txt", "one\ntwo\nmine\n");
    let second = turn(2, &|| {
        dir.write("a.txt", "two\nmine\n");
        dir.write("b.txt", "x\ny\n");
    });
    let mut undone = turn(3, &|| dir.write("c.txt", "z\n"));
    undone.undone = true;
    let turns = [first, second, undone];
    let sums = Changes {
        files: 2,
        added: 3,
        removed: 1,
        ..Changes::default()
    };
    assert_eq!(Changes::of_turns(3, &turns), Known::Is(sums.clone()));
    // The host keeps the newest turns only: then that is said.
    let Known::Is(late) = Changes::of_turns(3, &turns[1..]) else {
        panic!("not known");
    };
    assert_eq!((late.since_turn, late.added), (Some(2), 2));
    assert_eq!(Changes::of_turns(0, &[]), Known::Is(Changes::default()));
    assert!(matches!(Changes::of_turns(4, &[]), Known::Not(_)));
}

fn tested(tip: &str, at: u64, gates: &[(&str, &str)]) -> queue::Entry {
    let gates: Vec<_> = gates
        .iter()
        .map(|(name, status)| serde_json::json!({"name": name, "status": status}))
        .collect();
    let passed = gates.iter().all(|g| g["status"] == "passed");
    serde_json::from_value(serde_json::json!({
        "id": "mq-1", "name": "fix-1", "branch": "agent/fix-1", "added_by": "a", "added_at": 1,
        "state": "queued",
        "test": {"head": "h", "tip": tip, "tree": "t", "passed": passed, "at": at, "gates": gates}
    }))
    .unwrap()
}

// SPEC-0392/AK-5: Not run, Passed, Failed with its gate and Out of date are told apart.
#[test]
fn ak5_the_recorded_run_and_the_working_copy() {
    let holds = |commit: &str, changed| {
        Known::Is(CopyState {
            commit: commit.into(),
            changed,
        })
    };
    let q = queue::Queue {
        next: 3,
        entries: vec![
            tested("c2", 20, &[("Build", "passed"), ("Tests", "passed")]),
            tested("c1", 10, &[("Build", "passed"), ("Tests", "failed")]),
        ],
    };
    assert_eq!(Run::of_queue(&q, "other"), None);
    let run = Run::of_queue(&q, "fix-1").unwrap();
    let checks = |run: &Run, now| Checks::of(Some(run), &now);
    assert_eq!(
        checks(&run, holds("c2", 0)),
        Known::Is(Checks::Passed { at: 20 })
    );
    for later in [holds("c3", 0), holds("c2", 1)] {
        let old = Checks::OutOfDate {
            at: 20,
            passed: true,
        };
        assert_eq!(checks(&run, later), Known::Is(old));
    }
    let failed = Run::of_queue(
        &queue::Queue {
            next: 2,
            entries: vec![q.entries[1].clone()],
        },
        "fix-1",
    )
    .unwrap();
    assert_eq!(
        checks(&failed, holds("c1", 0)),
        Known::Is(Checks::Failed {
            at: 10,
            gate: "Tests".into()
        })
    );
    // What cannot be compared is not given as a result that holds.
    assert!(matches!(
        checks(&run, Known::Not(SAFE_MODE.into())),
        Known::Not(why) if why == SAFE_MODE
    ));
    let dirty = Run {
        copy: Some(CopyState {
            commit: "c2".into(),
            changed: 1,
        }),
        ..run.clone()
    };
    for unclear in [dirty, Run { copy: None, ..run }] {
        assert!(matches!(checks(&unclear, holds("c2", 1)), Known::Not(_)));
    }
}

// SPEC-0392/AK-5: only recorded gates are a check; a message "all tests pass" leaves Not run.
#[test]
fn ak5_the_agents_word_is_no_check() {
    let line = |time, event| Line {
        seq: 0,
        time,
        event,
    };
    let gate = |name: &str, passed| Event::CheckGate {
        gate: name.into(),
        passed,
        findings: 0,
    };
    let turn = || Event::Turn {
        turn: 1,
        prompt_chars: 1,
        duration_ms: 1,
        stop_reason: "end_turn".into(),
        cost_unknown: false,
    };
    assert_eq!(Run::of_history(&[line(1000, turn())]), None);
    let k = key("/p");
    let said = Facts {
        last_message: Some("all tests pass".into()),
        checks: Checks::of(
            None,
            &Known::Is(CopyState {
                commit: "c".into(),
                changed: 0,
            }),
        ),
        ..facts()
    };
    let s = session("s", Status::Ready);
    let t = Task::of(&k, &s, said, &say(&str::to_owned)).unwrap();
    assert_eq!(t.last_message.as_deref(), Some("all tests pass"));
    assert_eq!(t.checks, Known::Is(Checks::NotRun));

    let failed_then_passed = [
        line(1000, gate("Build", true)),
        line(2000, gate("Tests", false)),
        line(3000, gate("Build", true)),
        line(4000, gate("Tests", true)),
        line(5000, turn()),
    ];
    let newest = Run::of_history(&failed_then_passed).unwrap();
    assert_eq!((newest.at, newest.failed), (4, None));
    let older = Run::of_history(&failed_then_passed[..2]).unwrap();
    assert_eq!(older.failed.as_deref(), Some("Tests"));
}

// SPEC-0392/AK-6: no sum mixes currencies; estimates, unbilled and unknown turns are named.
#[test]
fn ak6_costs_are_never_mixed() {
    let turn = |cost_unknown| Event::Turn {
        turn: 1,
        prompt_chars: 1,
        duration_ms: 1,
        stop_reason: "end_turn".into(),
        cost_unknown,
    };
    let cost = |micros, currency: Option<&str>, estimate, billed| Event::Cost {
        model: "m".into(),
        input_tokens: 1,
        output_tokens: 1,
        cost_micros: micros,
        currency: currency.map(str::to_owned),
        estimate,
        billed,
    };
    let one = Cost::of(&[
        turn(false),
        cost(Some(1_200_000), Some("EUR"), false, None),
        cost(Some(300_000), Some("USD"), false, None),
        turn(false),
        cost(Some(420_000), Some("USD"), true, None),
        cost(Some(900_000), Some("USD"), true, Some(false)),
        turn(true),
        turn(false),
        // Two prices missing in one turn are one unknown turn.
        cost(None, None, true, None),
        cost(Some(5), None, true, None),
    ]);
    assert_eq!(
        one.words(),
        [
            "1.20 EUR",
            "0.30 USD",
            "≈ 0.42 USD",
            "≈ 0.90 USD, not billed",
            "2 turns of unknown cost"
        ]
    );
    assert_eq!(
        Cost::of(&[cost(Some(1), Some("EUR"), false, None)]).words(),
        ["< 0.01 EUR"]
    );

    let k = key("/p");
    let with = |id: &str, cost: Known<Cost>| Task {
        cost,
        ..task(&k, &session(id, Status::Working))
    };
    let two = Cost::of(&[cost(Some(800_000), Some("EUR"), false, None)]);
    let p = project(
        k.clone(),
        vec![
            with("a", Known::Is(one)),
            with("b", Known::Is(two)),
            with("c", Known::Not("Not recorded".into())),
        ],
    );
    let o = Overview::build(vec![this()], vec![p]);
    let words = o.projects[0].numbers.cost.words();
    assert_eq!(words[0], "2.00 EUR");
    assert_eq!(words[1], "0.30 USD");
    assert_eq!(
        words[4..],
        ["2 turns of unknown cost", "1 task of unknown cost"]
    );
    assert_eq!(o.now.cost, o.projects[0].numbers.cost);
}

// SPEC-0392/AK-7: a lost computer's rows stand last, are past, count for nothing now and have no
// action.
#[test]
fn ak7_a_lost_computer() {
    let id = ComputerId::Paired("SHA256:abc".into());
    let k = ProjectKey {
        computer: id.clone(),
        root: "/srv/a".into(),
    };
    let mut waits = task(&k, &session("codex-1", Status::NeedsApproval));
    waits.requests = vec![request("codex-1", 1, 100, "ls")];
    waits.cost = Known::Is(Cost {
        unknown_turns: 1,
        ..Cost::default()
    });
    let shown = shown(&waits);
    let runs = task(&k, &session("codex-2", Status::Working));
    let here = key("/z");
    let done = task(&here, &session("codex-1", Status::Working));
    let link = |as_of| Link::Lost {
        as_of,
        why: "The connection broke".into(),
    };
    let build = |link| {
        Overview::build(
            vec![computer(id.clone(), "Mini", link), this()],
            vec![
                project(k.clone(), vec![waits.clone(), runs.clone()]),
                project(here.clone(), vec![done.clone()]),
            ],
        )
    };
    let o = build(link(NOW - 180));
    assert_eq!(names(&o), ["z", "a"]);
    assert_eq!((o.now.waiting, o.now.running), (0, 1));
    assert_eq!(o.now.cost, Cost::default());
    assert_eq!((o.last_known.waiting, o.last_known.running), (1, 1));
    assert!(o.waiting.is_empty());
    let past = &o.projects[1].project.tasks[0];
    assert_eq!(o.state_words(past), "Was: needs approval");
    // The request can be read, not answered.
    assert_eq!(past.requests.len(), 1);
    let no = "No connection to Mini for 3 min";
    assert_eq!(o.can_act(&k, NOW, 0), Act::No(no.into()));
    assert_eq!(o.request(&shown, NOW, 0), Err(no.into()));
    assert_eq!(o.can_act(&here, NOW, 0), Act::Yes);
    for (ago, words) in [
        (7_200, "since 11:46"),
        (86_400, "for 1 day"),
        (3 * 86_400, "for 3 days"),
    ] {
        let Act::No(why) = build(link(NOW - ago)).can_act(&k, NOW, 0) else {
            panic!("it may act");
        };
        assert!(why.ends_with(words), "{why}");
    }
    // Back again it counts and can be answered.
    let back = build(Link::Live);
    assert_eq!(names(&back), ["a", "z"]);
    assert_eq!((back.now.waiting, back.waiting.len()), (1, 1));
    assert!(back.request(&shown, NOW, 0).is_ok());
}

// A private field keeps the struct from being written out here.
#[allow(clippy::field_reassign_with_default)]
fn request(id: &str, number: u64, asked_at: u64, command: &str) -> Request {
    let mut p = PendingPermission::default();
    p.request = number;
    p.asked_at = asked_at;
    p.kind = "execute".into();
    p.command = Some(command.into());
    p.cwd = Some("/p".into());
    Request::of(id, &p)
}

fn shown(t: &Task) -> Shown {
    Shown {
        task: t.key.clone(),
        number: t.requests[0].number,
        mark: t.requests[0].mark.clone(),
    }
}

// SPEC-0392/AK-8: the old row answers nothing when another request has its number, also after a
// new start.
#[test]
fn ak8_only_the_request_that_was_shown() {
    let k = key("/p");
    let waits = |started_at, r: Request| {
        let mut t = task(&k, &session("codex-1", Status::NeedsApproval));
        t.key.started_at = started_at;
        t.requests = vec![r];
        t
    };
    let first = waits(90, request("codex-1", 1, 100, "ls"));
    let old = shown(&first);
    let answer = |t: Task| {
        let o = Overview::build(vec![this()], vec![project(k.clone(), vec![t])]);
        o.request(&old, NOW, 0).map(|r| r.number)
    };
    let command = Asked::Command {
        text: "ls".into(),
        folder: Some("/p".into()),
    };
    assert_eq!(first.requests[0].asked, command);
    assert_eq!(answer(first), Ok(1));
    for other in [
        // Another command under the same number.
        waits(90, request("codex-1", 1, 100, "rm -r .")),
        // The same command asked again.
        waits(90, request("codex-1", 1, 101, "ls")),
        // After a new start: the same session, number and content.
        waits(500, request("codex-1", 1, 100, "ls")),
        waits(500, request("codex-1", 1, 510, "ls")),
        // The next request.
        waits(90, request("codex-1", 2, 100, "ls")),
    ] {
        assert_eq!(answer(other), Err(GONE.to_owned()));
    }
    let mut answered = task(&k, &session("codex-1", Status::Working));
    answered.key.started_at = 90;
    assert_eq!(answer(answered), Err(GONE.to_owned()));
}

// Behaviour 8: a copy is looked at once in five seconds, only while the overview is visible and
// only in a trusted project of this computer.
#[test]
fn the_working_copies_are_looked_at_seldom() {
    let far = ProjectKey {
        computer: ComputerId::Paired("x".into()),
        root: "/far".into(),
    };
    let (a, b) = (key("/a"), key("/b"));
    let one = |k: &ProjectKey| project(k.clone(), vec![task(k, &session("s", Status::Working))]);
    let mut untrusted = one(&b);
    untrusted.trust = Trust::SafeMode;
    let o = Overview::build(
        vec![this(), computer(far.computer.clone(), "Far", Link::Live)],
        vec![one(&a), untrusted, one(&far)],
    );
    let mut looks = Looks::default();
    assert!(looks.due(&o, false, NOW).is_empty());
    let due = looks.due(&o, true, NOW);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].project, a);
    assert!(looks.due(&o, true, NOW + 4).is_empty());
    assert_eq!(looks.due(&o, true, NOW + 5).len(), 1);
    // A clock set back does not stop them.
    assert_eq!(looks.due(&o, true, NOW - 100).len(), 1);
}

// Behaviour 8: a working copy's changes count from the commit it was made from, also after commits
// on both sides.
#[test]
fn a_working_copy_knows_its_first_commit() {
    let dir = Folder::new("made-from");
    let base = repo(&dir);
    agent_worktree::create(&dir.0, "fix-1", None).unwrap();
    let copy = dir.0.join(agent_worktree::WORKTREES_DIR).join("fix-1");
    for (at, name) in [(&copy, "theirs.txt"), (&dir.0, "mine.txt")] {
        std::fs::write(at.join(name), "x\n").unwrap();
        git(at, &["add", name]);
        git(at, &["commit", "-q", "-m", name]);
    }
    let found = agent_worktree::made_from(&dir.0, "fix-1");
    assert_eq!(found.as_deref(), Some(base.as_str()));
    assert_eq!(agent_worktree::made_from(&dir.0, "other"), None);
    let look = read_copy_trusted(&copy, found.as_deref());
    let changes = look.changes.is().unwrap();
    assert_eq!((changes.files, changes.commits), (1, Some(1)));
}

// SPEC-0392/AK-16: 50 projects with 200 tasks in under 10 ms of this thread's processor time.
#[test]
fn ak16_fifty_projects_in_ten_milliseconds() {
    let message = "The agent's newest message with some words in it. ".repeat(20);
    let sessions: Vec<Session> = (0..200u64)
        .map(|n| Session {
            since: 1_000 - n,
            unseen: n % 3 == 0,
            ..session(&format!("codex-{n}"), Status::ALL[(n % 9) as usize])
        })
        .collect();
    let mask = str::to_owned;
    let took = |_| {
        // What the process holds; putting it together is measured.
        let mut held: Vec<Facts> = sessions
            .iter()
            .map(|s| Facts {
                last_message: Some(message.clone()),
                requests: vec![request(&s.id, 1, 100, "cargo test")],
                ..facts()
            })
            .rev()
            .collect();
        let start = crate::thread_cpu::used();
        let clock = std::time::Instant::now();
        let projects: Vec<Project> = (0..50)
            .map(|p| {
                let k = key(&format!("/projects/p-{p}"));
                let tasks = sessions[p * 4..p * 4 + 4]
                    .iter()
                    .map(|s| Task::of(&k, s, held.pop().unwrap(), &say(&mask)).unwrap())
                    .collect();
                Project {
                    window: true,
                    ..project(k, tasks)
                }
            })
            .collect();
        let o = Overview::build(vec![this()], projects);
        assert_eq!(o.projects.len(), 50);
        assert!(!o.waiting.is_empty());
        match (start, crate::thread_cpu::used()) {
            (Some(a), Some(b)) => b.saturating_sub(a),
            _ => clock.elapsed(),
        }
    };
    let best = (0..5).map(took).min().unwrap();
    println!("put together in {best:?}");
    assert!(best < std::time::Duration::from_millis(10), "{best:?}");
}
