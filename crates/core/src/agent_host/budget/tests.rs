//! A budget across agents (`SPEC-0348` v9.6 behaviours 62–64, AK-29).

use std::path::Path;

use serde_json::{Value, json};

use super::*;
use crate::agent_host::adapter::tests::{fake, host, settled, turn};
use crate::agent_host::adapter::{AdapterSettings, Feature};
use crate::agent_host::{AgentHost, AgentState, load_host_config, plan, test_folder};

/// Writes `text` as the person's `agent-host.toml` in `settings` and reads it for `root`.
fn file(settings: &Path, root: &Path, text: &str) -> Option<String> {
    let f = settings.join(crate::agent_host::HOST_FILE);
    std::fs::write(&f, text).unwrap();
    load_host_config(&f, root).problem
}

/// A workspace and a settings folder whose person's file set no cap yet, so the sums file is made.
fn folders() -> (std::path::PathBuf, std::path::PathBuf) {
    let (root, settings) = (
        test_folder("ferris-idea-budget"),
        test_folder("ferris-idea-budget-settings"),
    );
    assert_eq!(file(&settings, &root, "max_agents = 2\n"), None);
    (root, settings)
}

fn ledger(root: &Path) -> Ledger {
    Ledger::new(canon(root))
}

#[test]
fn the_file_sets_the_budget_and_a_broken_file_keeps_it() {
    let (root, settings) = folders();
    assert_eq!(
        file(
            &settings,
            &root,
            "[budget]\ntotal_micros = 9000\nper_conductor_micros = 4000\n"
        ),
        None
    );
    let set = json!({"total_micros": 9000, "per_conductor_micros": 4000, "spent_micros": 0, "conductors": {}});
    assert_eq!(ledger(&root).view(), set);
    for (text, words) in [
        (
            "[budget]\ntotal_micros = 0\n",
            "budget.total_micros must be 1 to",
        ),
        (
            "[budget]\nper_conductor_micros = 1000000000001\n",
            "budget.per_conductor_micros must be 1 to",
        ),
        ("[budget]\nmost = 1\n", "unknown field"),
    ] {
        let p = file(&settings, &root, text).expect("a problem");
        assert!(p.contains(words), "{text}: {p}");
        assert_eq!(ledger(&root).view(), set, "a broken file keeps the budget");
    }
    // The person's file without the table, or without the file, lifts it.
    assert_eq!(file(&settings, &root, "max_agents = 2\n"), None);
    assert_eq!(
        ledger(&root).view(),
        json!({"spent_micros": 0, "conductors": {}})
    );
    assert_eq!(
        cost(Some(
            &json!([{"cost_micros": 3, "currency": "USD"}, {"cost_micros": 4, "currency": "USD"}])
        )),
        Some(7)
    );
    assert_eq!(
        cost(Some(&json!([{"cost_micros": 3, "currency": "EUR"}]))),
        None
    );
    assert_eq!(cost(Some(&json!([]))), None);
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

fn start(host: &AgentHost, root: &Path, d: &crate::agent_host::AgentDef) -> Result<String, String> {
    let id = host.start(d, plan(d, root, |n| std::env::var_os(n)).unwrap(), 4)?;
    assert_eq!(settled(host, &id).state, AgentState::WaitingForInput);
    Ok(id)
}

/// The `budget` lines of the agent log: agent, refused, caller, reason.
fn refusals(root: &Path) -> Vec<(String, String, Option<String>, String)> {
    let text =
        std::fs::read_to_string(root.join(crate::permissions::AGENT_LOG)).unwrap_or_default();
    text.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["action"] == "budget" && v["refused"].is_string())
        .map(|v| {
            let s = |k: &str| v[k].as_str().map(str::to_owned);
            (
                s("agent").unwrap(),
                s("refused").unwrap(),
                s("caller"),
                s("reason").unwrap(),
            )
        })
        .collect()
}

#[test]
fn budgets_across_agents_refuse_starts_and_prompts_and_log_each() {
    let (root, settings) = folders();
    assert_eq!(
        file(
            &settings,
            &root,
            "[budget]\ntotal_micros = 20000\nper_conductor_micros = 4000\n"
        ),
        None
    );
    let host = host(&root);
    let reports = fake(AdapterSettings {
        declares: vec![Feature::Usage],
        ..Default::default()
    });
    // An agent that cannot report its use cannot be checked against the budget.
    let e = start(&host, &root, &fake(AdapterSettings::default())).unwrap_err();
    assert!(e.contains("does not report its use"), "{e}");

    // The person's agent and one an MCP caller started; neither has a budget of its own.
    let person = start(&host, &root, &reports).unwrap();
    host.check_start_budget(&reports, "mcp:one").unwrap();
    let ones = start(&host, &root, &reports).unwrap();
    host.conducted_by(&ones, "mcp:one");
    assert_eq!(turn(&host, &ones, "usage-usd").state, AgentState::Idle);
    let e = host.prompt(&ones, "hello").unwrap_err();
    assert!(
        e.contains("`mcp:one` started is used up: 4500 of 4000"),
        "{e}"
    );
    let e = host.check_start_budget(&reports, "mcp:one").unwrap_err();
    assert!(e.contains("used up"), "{e}");
    host.check_start_budget(&reports, "mcp:two").unwrap();

    // A turn with unknown use: that agent takes no further prompt.
    turn(&host, &person, "hello");
    let e = host.prompt(&person, "hello").unwrap_err();
    assert!(e.contains("budget across agents cannot be checked"), "{e}");
    host.stop(&person).unwrap();
    host.stop(&ones).unwrap();

    // The person's agents count toward the total only; the sums stay after they end.
    let third = start(&host, &root, &reports).unwrap();
    assert_eq!(turn(&host, &third, "usage-usd").state, AgentState::Idle);
    assert_eq!(
        host.budget_view(),
        json!({"total_micros": 20000, "per_conductor_micros": 4000, "spent_micros": 9000,
               "conductors": {"mcp:one": {"spent_micros": 4500}}})
    );
    // The person lowers the total: every prompt and start is refused.
    assert_eq!(
        file(&settings, &root, "[budget]\ntotal_micros = 9000\n"),
        None
    );
    let e = host.prompt(&third, "hello").unwrap_err();
    assert!(
        e.contains("budget across agents is used up: 9000 of 9000"),
        "{e}"
    );
    let e = start(&host, &root, &reports).unwrap_err();
    assert!(e.contains("used up"), "{e}");
    host.stop(&third).unwrap();

    let got: Vec<(String, String, Option<String>)> = refusals(&root)
        .into_iter()
        .map(|(a, r, c, _)| (a, r, c))
        .collect();
    let one = Some("mcp:one".to_owned());
    assert_eq!(
        got,
        [
            ("fake".to_owned(), "start".to_owned(), None),
            (ones.clone(), "prompt".to_owned(), one.clone()),
            ("fake".to_owned(), "start".to_owned(), one),
            (person, "prompt".to_owned(), None),
            (third, "prompt".to_owned(), None),
            ("fake".to_owned(), "start".to_owned(), None),
        ]
    );
    assert!(refusals(&root).iter().all(|r| !r.3.is_empty()));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// AK-31 (behaviour 66): the sums go on in a new host from the kept file; a lost file is the cap.
#[test]
fn the_sums_are_kept_and_a_lost_file_is_the_cap() {
    let (root, settings) = folders();
    let sums = kept::sums_file(&settings.join(crate::agent_host::HOST_FILE));
    assert!(sums.starts_with(&settings) && !sums.starts_with(&root));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&sums).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    assert_eq!(
        file(
            &settings,
            &root,
            "[budget]\ntotal_micros = 20000\nper_conductor_micros = 4000\n"
        ),
        None
    );
    let reports = fake(AdapterSettings {
        declares: vec![Feature::Usage],
        ..Default::default()
    });
    let id = {
        let first = host(&root);
        first.check_start_budget(&reports, "mcp:one").unwrap();
        let id = start(&first, &root, &reports).unwrap();
        first.conducted_by(&id, "mcp:one");
        assert_eq!(turn(&first, &id, "usage-usd").state, AgentState::Idle);
        first.stop(&id).unwrap();
        id
    };
    // Ferris IDEA started again: a new host goes on from the kept sums.
    let again = host(&root);
    assert_eq!(
        again.budget_view(),
        json!({"total_micros": 20000, "per_conductor_micros": 4000, "spent_micros": 4500,
               "conductors": {"mcp:one": {"spent_micros": 4500}}})
    );
    assert!(
        again
            .check_start_budget(&reports, "mcp:one")
            .unwrap_err()
            .contains("used up")
    );
    // A resume keeps the hosted id, so its use still counts toward its caller.
    assert_eq!(ledger(&root).charge(&id, Some(100)), None);
    assert_eq!(
        again.budget_view()["conductors"]["mcp:one"]["spent_micros"],
        4600
    );

    // A broken file is the cap and is never written over.
    std::fs::write(&sums, "{").unwrap();
    let e = again.check_start_budget(&reports, "mcp:two").unwrap_err();
    assert!(e.contains("are lost") && e.contains("is broken"), "{e}");
    assert_eq!(ledger(&root).charge(&id, Some(1)), None);
    assert_eq!(std::fs::read_to_string(&sums).unwrap(), "{");
    // A missing one too, also after the person's file with the cap is read again.
    std::fs::remove_file(&sums).unwrap();
    assert_eq!(
        file(&settings, &root, "[budget]\ntotal_micros = 20000\n"),
        None
    );
    let e = start(&again, &root, &reports).unwrap_err();
    assert!(e.contains("is missing"), "{e}");
    assert!(!sums.exists());
    // Only the person lifts it: their file without `[budget]` makes the sums file again.
    assert_eq!(file(&settings, &root, "max_agents = 2\n"), None);
    assert!(sums.exists());
    again.check_start_budget(&reports, "mcp:two").unwrap();

    let lost = refusals(&root)
        .into_iter()
        .filter(|r| r.3.contains("are lost"))
        .map(|r| r.1)
        .collect::<Vec<_>>();
    assert_eq!(lost, ["start", "start"]);
    let log = std::fs::read_to_string(root.join(crate::permissions::AGENT_LOG)).unwrap();
    assert!(
        log.lines().any(|l| l.contains("\"failed\":\"count\"")),
        "{log}"
    );
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// AK-34 (behaviour 68): changes take turns under the lock, and use that waits too long is kept,
/// counts as the cap and is added once the lock is free.
#[test]
fn changes_of_the_sums_take_turns_and_none_is_lost() {
    let (root, settings) = folders();
    let sums = kept::sums_file(&settings.join(crate::agent_host::HOST_FILE));
    assert_eq!(
        file(&settings, &root, "[budget]\ntotal_micros = 1000000\n"),
        None
    );
    // Two hosts of one workspace, many turns at once.
    let (a, b) = (
        std::sync::Arc::new(ledger(&root)),
        std::sync::Arc::new(ledger(&root)),
    );
    let threads: Vec<_> = (0..8)
        .map(|i| {
            let l = if i % 2 == 0 { a.clone() } else { b.clone() };
            std::thread::spawn(move || {
                for _ in 0..25 {
                    assert_eq!(l.charge("fake-1", Some(1)), None);
                }
            })
        })
        .collect();
    threads.into_iter().for_each(|t| t.join().unwrap());
    assert_eq!(kept::read(&sums, &canon(&root)).unwrap().total_micros, 200);

    // Another holder keeps the lock: the change waits, is kept, and the cap counts as reached.
    let lock_file = kept::lock_file(&sums);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&lock_file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let holder = std::fs::OpenOptions::new()
        .write(true)
        .open(&lock_file)
        .unwrap();
    holder.lock().unwrap();
    assert_eq!(a.charge("fake-1", Some(5)), None);
    let e = a.refuse_start("fake", None, true).unwrap_err();
    assert!(e.contains("could not be counted yet"), "{e}");
    let log = std::fs::read_to_string(root.join(crate::permissions::AGENT_LOG)).unwrap();
    assert!(
        log.lines()
            .any(|l| l.contains("\"failed\":\"count\"") && l.contains("was not free")),
        "{log}"
    );
    holder.unlock().unwrap();
    a.refuse_start("fake", None, true).unwrap();
    assert_eq!(kept::read(&sums, &canon(&root)).unwrap().total_micros, 205);
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// The second process of `two_processes_add_at_once_and_none_is_lost`: the sums file, the
/// workspace and the folder of the start signals.
const CHILD_ENV: &str = "FERRIS_IDEA_TEST_BUDGET_CHILD";
/// Turns each process charges.
const EACH: u64 = 150;

/// Reads the person's file beside `sums` for `root` and charges `EACH` turns of use 1 through the
/// host's ledger. A change whose lock is not free in time is refused and kept by the ledger
/// (behaviour 68), never unwrapped here: a loaded host may keep the other process's turns
/// waiting for longer than the lock wait.
fn charge_each(sums: &Path, root: &Path) -> Ledger {
    let host_file = sums.with_file_name(crate::agent_host::HOST_FILE);
    assert_eq!(load_host_config(&host_file, root).problem, None);
    let l = ledger(root);
    for _ in 0..EACH {
        assert_eq!(l.charge("fake-1", Some(1)), None);
    }
    l
}

/// Waits until `path` exists, at most 30 s.
fn until_exists(path: &Path) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !path.exists() {
        assert!(
            std::time::Instant::now() < end,
            "{} never came",
            path.display()
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The child role: runs only when the parent test starts this binary with [`CHILD_ENV`].
#[test]
fn budget_child_process() {
    let Some(v) = std::env::var_os(CHILD_ENV) else {
        return;
    };
    let v = v.to_string_lossy().into_owned();
    let mut parts = v.split('\n');
    let (sums, root, signals) = (
        std::path::PathBuf::from(parts.next().unwrap()),
        std::path::PathBuf::from(parts.next().unwrap()),
        std::path::PathBuf::from(parts.next().unwrap()),
    );
    std::fs::write(signals.join("ready"), "").unwrap();
    until_exists(&signals.join("go"));
    let l = charge_each(&sums, &root);
    // Both charged: each writes what it kept while the other waits, so the lock is free.
    std::fs::write(signals.join("charged"), "").unwrap();
    until_exists(&signals.join("write"));
    assert!(
        l.written("fake-1"),
        "the second process kept use it could not write"
    );
}

/// v10.3 behaviour 68: the lock of the sums file is the whole wait. While one thread holds the
/// lock of one sums file in the middle of its change, a change of another sums file in the same
/// process goes through at once, and a change of the same file from another thread waits for that
/// lock alone; no lock of the process comes before it.
#[test]
fn a_change_waits_for_its_own_files_lock_alone() {
    let (root, one) = folders();
    let (_, other) = folders();
    let root = canon(&root);
    let (a, b) = (
        kept::sums_file(&one.join(crate::agent_host::HOST_FILE)),
        kept::sums_file(&other.join(crate::agent_host::HOST_FILE)),
    );
    kept::make_if_missing(&a);
    kept::make_if_missing(&b);
    let (inside_tx, inside) = std::sync::mpsc::channel();
    let (go, go_rx) = std::sync::mpsc::channel::<()>();
    let (path, at) = (a.clone(), root.clone());
    let holder = std::thread::spawn(move || {
        kept::update(&path, &at, |s| {
            inside_tx.send(()).unwrap();
            go_rx.recv().unwrap();
            s.add("fake-1", 1);
        })
    });
    inside.recv().unwrap();
    // The holder is inside its change of `a`: `b` is another file, so nothing waits. Run beside
    // the holder, so that a change that did wait for it fails here instead of hanging the test.
    let (path, at) = (b.clone(), root.clone());
    let (done_tx, done) = std::sync::mpsc::channel();
    std::thread::spawn(move || done_tx.send(kept::update(&path, &at, |s| s.add("fake-1", 7))));
    let changed = done.recv_timeout(std::time::Duration::from_secs(30));
    if changed.is_err() {
        go.send(()).unwrap();
        panic!("the change of another sums file waited for the holder of the first");
    }
    assert_eq!(changed, Ok(Ok(())));
    assert_eq!(kept::read(&b, &root).unwrap().total_micros, 7);
    // A change of `a` from this thread waits for the holder's lock and then goes through.
    let (path, at) = (a.clone(), root.clone());
    let second = std::thread::spawn(move || kept::update(&path, &at, |s| s.add("fake-1", 2)));
    go.send(()).unwrap();
    assert_eq!(holder.join().unwrap(), Ok(()));
    assert_eq!(second.join().unwrap(), Ok(()));
    assert_eq!(kept::read(&a, &root).unwrap().total_micros, 3);
    for d in [&root, &one, &other] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// AK-34 (behaviour 68) across processes: this test binary again as a second process, both
/// charging at the same moment; changes refused for want of the lock are kept, and once each has
/// written what it kept the total is exact.
#[test]
fn two_processes_add_at_once_and_none_is_lost() {
    let (root, settings) = folders();
    let root = canon(&root);
    assert_eq!(
        file(&settings, &root, "[budget]\ntotal_micros = 1000000\n"),
        None
    );
    let sums = kept::sums_file(&settings.join(crate::agent_host::HOST_FILE));
    let signals = test_folder("ferris-idea-budget-signals");
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "agent_host::budget::tests::budget_child_process",
            "--test-threads",
            "1",
        ])
        .env(
            CHILD_ENV,
            format!(
                "{}\n{}\n{}",
                sums.display(),
                root.display(),
                signals.display()
            ),
        )
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    until_exists(&signals.join("ready"));
    std::fs::write(signals.join("go"), "").unwrap();
    let l = charge_each(&sums, &root);
    until_exists(&signals.join("charged"));
    assert!(
        l.written("fake-1"),
        "the first process kept use it could not write"
    );
    std::fs::write(signals.join("write"), "").unwrap();
    assert!(child.wait().unwrap().success(), "the second process failed");
    assert_eq!(kept::read(&sums, &root).unwrap().total_micros, 2 * EACH);
    let log = std::fs::read_to_string(root.join(crate::permissions::AGENT_LOG)).unwrap_or_default();
    let refused = log
        .lines()
        .filter(|l| l.contains("\"failed\":\"count\""))
        .count();
    println!("changes refused for want of the lock and kept: {refused}");
    for d in [&root, &settings, &signals] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// v10.4 behaviour 68a: who waits for the sums has them before the one that holds them, however
/// soon that one asks again.
#[test]
fn who_waits_goes_before_who_just_changed() {
    let (root, settings) = folders();
    let sums = kept::sums_file(&settings.join(crate::agent_host::HOST_FILE));
    for round in 0..50 {
        let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let held = kept::locked(&sums).unwrap();
        let (path, seen) = (sums.clone(), order.clone());
        let waiter = std::thread::spawn(move || {
            let _held = kept::locked(&path).unwrap();
            seen.lock().unwrap().push("waited");
        });
        // Asks again once the other is next in line: nobody else keeps this lock, not even a program
        // another test is just starting (v10.5, `file_lock::Held`).
        let line = std::fs::File::open(kept::next_file(&sums)).unwrap();
        while line.try_lock().is_ok() {
            line.unlock().unwrap();
            assert!(!waiter.is_finished(), "the waiter passed the holder");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        drop(held);
        let again = kept::locked(&sums).unwrap();
        order.lock().unwrap().push("again");
        drop(again);
        waiter.join().unwrap();
        assert_eq!(*order.lock().unwrap(), ["waited", "again"], "round {round}");
    }
    for d in [&root, &settings] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// The most changes of a writer changing back to back while one other change waits for the lock
/// (v10.2 behaviour 68a). Every free moment wakes the waiter; on Linux it still races the writer's
/// next try, and up to 41 passed it in 900 waits of a probe beside up to 18 busy processes. Up to
/// v10.2 a change first waited for a lock of the whole process, which other tests of this binary
/// held while they waited for their own sums files: 282 changes passed then (v10.3). Since v10.4
/// the waiter is next in line: 17 at most in 3364 waits, nearly always one.
const SLIPPED_MAX: u64 = 100;

/// The writer of `a_writer_changing_back_to_back_keeps_no_one_out`: the sums file, the workspace
/// and the folder of the signals.
const WRITER_ENV: &str = "FERRIS_IDEA_TEST_BUDGET_WRITER";

/// The writer role: changes the sums back to back until told to stop.
#[test]
fn budget_writer_process() {
    let Some(v) = std::env::var_os(WRITER_ENV) else {
        return;
    };
    let v = v.to_string_lossy().into_owned();
    let mut parts = v.split('\n').map(std::path::PathBuf::from);
    let (sums, root, signals) = (
        parts.next().unwrap(),
        parts.next().unwrap(),
        parts.next().unwrap(),
    );
    let stop = signals.join("stop");
    let mut first = true;
    while !stop.exists() {
        // Its own changes may wait for the other's; only the other's waits are checked.
        if kept::update(&sums, &root, |s| s.add("fake-1", 1)).is_ok() && first {
            std::fs::write(signals.join("writing"), "").unwrap();
            first = false;
        }
    }
}

/// v10.2 behaviour 68a: while another process changes the sums back to back, each change of
/// this one still takes the lock within the wait.
#[test]
fn a_writer_changing_back_to_back_keeps_no_one_out() {
    let (root, settings) = folders();
    let root = canon(&root);
    let sums = kept::sums_file(&settings.join(crate::agent_host::HOST_FILE));
    let signals = test_folder("ferris-idea-budget-writer");
    let mut writer = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "agent_host::budget::tests::budget_writer_process",
            "--test-threads",
            "1",
        ])
        .env(
            WRITER_ENV,
            format!(
                "{}\n{}\n{}",
                sums.display(),
                root.display(),
                signals.display()
            ),
        )
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    until_exists(&signals.join("writing"));
    // Counted, not timed: how many of the writer's changes land while one change of this
    // process waits, whether that change then takes the lock or is refused past the wait.
    let total = || kept::read(&sums, &root).unwrap().total_micros;
    let mut passed = Vec::new();
    for _ in 0..30 {
        let before = total();
        let mut at_lock = None;
        let taken = kept::update(&sums, &root, |s| {
            at_lock = Some(s.total_micros);
            s.add("fake-2", 1);
        });
        passed.push(at_lock.unwrap_or_else(total) - before);
        if let Err(e) = taken {
            println!("refused beside the writer: {e}");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::fs::write(signals.join("stop"), "").unwrap();
    assert!(writer.wait().unwrap().success(), "the writer failed");
    passed.sort_unstable();
    println!("the writer's changes while one change waited, sorted: {passed:?}");
    assert!(
        passed[passed.len() - 1] <= SLIPPED_MAX,
        "the writer changed the sums {} times while another change waited",
        passed[passed.len() - 1]
    );
    for d in [&root, &settings, &signals] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// SPEC-0367 v2 AK-5: a session at its cap of tool calls ends its turn, takes no further prompt
/// and is logged; its use is kept, so a session of the same agent and id picked up by a new host
/// is still at the cap; running time has its cap too.
#[test]
fn session_budgets_end_the_turn_refuse_prompts_and_are_kept() {
    let (root, settings) = folders();
    assert_eq!(
        file(
            &settings,
            &root,
            "[budget]\nsession_calls = 2\nsession_files = 9\n"
        ),
        None
    );
    let host = host(&root);
    let agent = fake(AdapterSettings::default());
    let id = start(&host, &root, &agent).unwrap();
    host.prompt(&id, "calls-then-hang").unwrap();
    let s = host
        .wait(&id, std::time::Duration::from_secs(30), |s| {
            s.turns > 0 && s.state != AgentState::Working
        })
        .unwrap();
    assert_ne!(s.state, AgentState::Working, "the turn ended at the cap");
    let e = host.prompt(&id, "hello").unwrap_err();
    assert!(e.contains("2 of 2 tool calls"), "{e}");
    let logged = refusals(&root);
    assert!(
        logged.iter().any(|(a, what, _, why)| *a == id
            && what == "call"
            && why.contains("2 of 2 tool calls")),
        "{logged:?}"
    );
    let view = ledger(&root).view();
    assert_eq!(view["session_calls"], 2);
    assert_eq!(view["sessions"][0]["session"], "fake/s1");
    assert_eq!(view["sessions"][0]["calls"], 2);
    assert_eq!(view["sessions"][0]["files"], 2);
    host.stop(&id).unwrap();

    // A new host: the session `s1` of `fake` is still at its cap (behaviour 12).
    let again = super::super::adapter::tests::host(&root);
    let id = start(&again, &root, &agent).unwrap();
    let e = again.prompt(&id, "hello").unwrap_err();
    assert!(e.contains("tool calls"), "{e}");
    again.stop(&id).unwrap();

    // Running time: one second.
    let (root2, settings2) = folders();
    assert_eq!(
        file(&settings2, &root2, "[budget]\nsession_seconds = 1\n"),
        None
    );
    let timed = super::super::adapter::tests::host(&root2);
    let id = start(&timed, &root2, &agent).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let e = timed.prompt(&id, "hello").unwrap_err();
    assert!(e.contains("seconds of running time"), "{e}");
    timed.stop(&id).unwrap();
    for d in [&root, &settings, &root2, &settings2] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// SPEC-0393 AK-7: a turn in which the agent reports nothing ends at the cap of running time, without
/// anybody asking about it, and its session takes no further prompt; a session without that cap
/// goes on beside it.
#[test]
fn a_silent_turn_ends_at_the_cap_of_running_time() {
    let agent = fake(AdapterSettings::default());
    let silent = |limits: &str| {
        let (root, settings) = folders();
        assert_eq!(file(&settings, &root, limits), None);
        let host = host(&root);
        let id = start(&host, &root, &agent).unwrap();
        host.prompt(&id, "hang").unwrap();
        (host, id, [root, settings])
    };
    let (free, other, free_dirs) = silent("[budget]\nsession_calls = 100\n");
    let (host, id, dirs) = silent("[budget]\nsession_seconds = 2\n");
    let begun = std::time::Instant::now();
    let s = host
        .wait(&id, std::time::Duration::from_secs(30), |s| {
            s.state != AgentState::Working
        })
        .unwrap();
    assert_eq!(s.state, AgentState::Idle, "{s:?}");
    assert!(s.detail.contains("seconds of running time"), "{s:?}");
    println!("ended {:?} after the prompt", begun.elapsed());
    let e = host.prompt(&id, "hello").unwrap_err();
    assert!(e.contains("seconds of running time"), "{e}");
    let logged = refusals(&dirs[0]);
    assert!(
        logged
            .iter()
            .any(|(a, what, _, why)| *a == id && what == "call" && why.contains("running time")),
        "{logged:?}"
    );
    assert_eq!(free.snapshot(&other).unwrap().state, AgentState::Working);
    host.stop(&id).unwrap();
    free.stop(&other).unwrap();
    for d in dirs.iter().chain(&free_dirs) {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// SPEC-0367 v2 AK-6: each agent a conductor starts gets its share of the conductor's
/// unallocated budget; a delegate past its share takes no prompt; a start finds no share while
/// the running delegates hold the rest, and an ended delegate gives its share back.
#[test]
fn delegates_get_shares_of_their_conductors_budget() {
    let (root, settings) = folders();
    assert_eq!(
        file(
            &settings,
            &root,
            "[budget]\nper_conductor_micros = 10000\nshare_percent = 50\n"
        ),
        None
    );
    let host = host(&root);
    let reports = fake(AdapterSettings {
        declares: vec![Feature::Usage],
        ..Default::default()
    });
    let delegate = |host: &AgentHost| -> Result<String, String> {
        host.check_start_budget(&reports, "mcp:one")?;
        let id = start(host, &root, &reports)?;
        host.conducted_by(&id, "mcp:one");
        Ok(id)
    };
    let first = delegate(&host).unwrap();
    let second = delegate(&host).unwrap();
    let view = ledger(&root).view();
    assert_eq!(view["shares"][&first]["share_micros"], 5000);
    assert_eq!(view["shares"][&second]["share_micros"], 2500);
    // 4500 of 5000, then 9000: the first is past its share.
    turn(&host, &first, "usage-usd");
    turn(&host, &first, "usage-usd");
    let e = host.prompt(&first, "hello").unwrap_err();
    assert!(
        e.contains("its share of the budget of `mcp:one` is used up"),
        "{e}"
    );
    // 9000 spent and 2500 held by the second: nothing is left to give.
    let e = delegate(&host).unwrap_err();
    assert!(e.contains("held in full as shares"), "{e}");
    // The second ends: its share comes back, and a new delegate gets half of the 1000 left.
    host.stop(&second).unwrap();
    let back = (0..300).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        ledger(&root).view()["shares"].get(&second).is_none()
    });
    assert!(back, "the ended delegate's share is given back");
    let third = delegate(&host).unwrap();
    assert_eq!(ledger(&root).view()["shares"][&third]["share_micros"], 500);
    let logged = refusals(&root);
    assert!(
        logged.iter().any(|(_, what, caller, why)| what == "start"
            && caller.as_deref() == Some("mcp:one")
            && why.contains("held in full")),
        "{logged:?}"
    );
    for id in [&first, &third] {
        host.stop(id).unwrap();
    }
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// `SPEC-0348` AK-36: a turn without a price is counted as unknown, not as 0; while a cap is set
/// that covers it, starts and prompts are refused with the reason; the person's file without a
/// budget lifts it and the count stays.
#[test]
fn a_turn_without_a_price_holds_the_caps_it_counts_toward() {
    let (root, settings) = folders();
    let l = ledger(&root);
    assert!(without_price(Some(
        &json!([{"model": "a", "input_tokens": 4}])
    )));
    assert!(without_price(Some(
        &json!([{"cost_micros": 3, "currency": "USD"}, {"model": "b"}])
    )));
    for known in [json!([]), json!([{"cost_micros": 0, "currency": "USD"}])] {
        assert!(!without_price(Some(&known)), "{known}");
    }
    assert!(!without_price(None));

    // Without a cap: counted and said, nothing refused, and no later cap is held by it.
    l.unpriced("own-1");
    assert_eq!(l.view()["unpriced_turns"], 1);
    assert_eq!(l.view()["spent_micros"], 0);
    let total = "[budget]\ntotal_micros = 9000\n";
    let each = "[budget]\nper_conductor_micros = 4000\n";
    assert_eq!(file(&settings, &root, total), None);
    assert_eq!(l.refuse_start("fake", None, true), Ok(()));

    // Under the total cap: every start and prompt, also of another agent.
    l.unpriced("own-1");
    for refused in [
        l.refuse_start("fake", None, true),
        l.refuse_start("fake", Some("ci"), true),
        l.refuse_prompt("other-1"),
    ] {
        let why = refused.unwrap_err();
        assert!(why.starts_with("1 turn reported no price in USD"), "{why}");
        assert!(why.contains("counts as used up"), "{why}");
    }
    assert_eq!(l.view()["unpriced_turns"], 2);
    assert_eq!(l.view()["unjudged_turns"], 1);
    // Another host of the workspace, as after a restart, refuses too.
    assert!(ledger(&root).refuse_start("fake", None, true).is_err());

    // Changing the cap lifts nothing; the file without a budget does.
    assert_eq!(file(&settings, &root, each), None);
    assert_eq!(file(&settings, &root, total), None);
    assert!(l.refuse_start("fake", None, true).is_err());
    assert_eq!(file(&settings, &root, "max_agents = 2\n"), None);
    assert_eq!(file(&settings, &root, each), None);
    assert_eq!(l.refuse_start("fake", None, true), Ok(()));
    assert_eq!(l.view()["unpriced_turns"], 2, "the count stays");

    // Under a conductor's cap: its agents alone.
    l.conducted("ci-1", "ci");
    l.unpriced("ci-1");
    assert!(l.refuse_start("fake", Some("ci"), true).is_err());
    assert!(l.refuse_prompt("ci-1").is_err());
    assert_eq!(l.refuse_start("fake", Some("lint"), true), Ok(()));
    assert_eq!(l.refuse_start("fake", None, true), Ok(()));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}
