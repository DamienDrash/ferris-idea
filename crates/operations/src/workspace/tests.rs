use std::path::Path;

use super::*;
use crate::{budget::Scope, start_checks::tests::passed};

/// 2026-12-21 in Unix seconds.
const NOW: u64 = 1_797_811_200;

fn limits() -> Limits {
    Limits {
        max_role: Role::Admin,
        vcpus: 2,
        memory_mib: 4096,
        max_running: 2,
        idle_minutes: 30,
        max_hours: 12,
        budgets: Budgets::default(),
    }
}

/// The server's workspaces after its first start, with `usage/` in `dir`.
fn server(dir: &Path, limits: Limits) -> Workspaces {
    let mut w = Workspaces::open(dir.join("running.json"), limits, "1.0", NOW);
    w.cleared().unwrap();
    w
}

fn ask<'a>(project: &'a str, person: &'a str) -> Ask<'a> {
    Ask {
        project,
        person,
        role: Role::Runner,
        id: project,
    }
}

fn on_disk(dir: &Path) -> Vec<Entry> {
    running::load(&dir.join("running.json"), u64::MAX).unwrap()
}

/// SPEC-0386 AK-20 (rules): ten starts at once make one container, listed before it is made and
/// charged to the one who started it.
#[test]
fn ten_starts_make_one_container() {
    let dir = tempfile::tempdir().unwrap();
    let (mut w, mut m) = (server(dir.path(), limits()), Meter::default());
    assert_eq!(
        w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW),
        Ok(Start::Make)
    );
    let listed = on_disk(dir.path());
    assert_eq!((listed.len(), listed[0].starter.as_str()), (1, "ada"));
    for _ in 1..10 {
        let start = w.start(ask("p", "bob"), &Checks::default(), Some(&mut m), NOW);
        assert_eq!(start, Ok(Start::Joined));
    }
    assert!(w.running("p", NOW));
    assert_eq!(
        w.start(ask("p", "bob"), &passed(), None, NOW),
        Ok(Start::Runs)
    );
    // A stop is not overtaken by a late "running", nor by a start before the container is gone.
    assert_eq!(w.stop_by("p", "bob", Role::Editor), Err(Refusal::Role));
    assert_eq!(w.stop_by("p", "bob", Role::Runner), Ok(true));
    assert!(!w.running("p", NOW) && !w.stop("p", Cause::Shutdown));
    assert_eq!(w.state("p"), State::Stopping(Cause::Person("bob".into())));
    let start = w.start(ask("p", "bob"), &passed(), Some(&mut m), NOW);
    assert_eq!(start, Err(Refusal::NotGone));
    w.gone("p", None, Some(&mut m), NOW + 3600).unwrap();
    assert_eq!(
        (w.state("p"), on_disk(dir.path())),
        (State::Stopped, vec![])
    );
    let statement = m.statement(1, None);
    assert_eq!(statement[0], "ada p: 2.000 vCPU-hours, 4.000 GiB-hours");
}

/// SPEC-0386 AK-20 (rules): each refusal lists nothing, in the order of behaviour 53.
#[test]
fn a_refused_start_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut tight = limits();
    tight.budgets.vcpu_hours_per_person = Some(1);
    let (mut w, mut m) = (server(dir.path(), tight.clone()), Meter::default());
    for role in [Role::Viewer, Role::Editor] {
        let low = Ask {
            role,
            ..ask("p", "ada")
        };
        assert_eq!(
            w.start(low, &passed(), Some(&mut m), NOW),
            Err(Refusal::Role)
        );
    }
    assert_eq!(
        w.start(ask("p", "ada"), &passed(), None, NOW),
        Err(Refusal::Meter)
    );
    let unchecked = w.start(ask("p", "ada"), &Checks::default(), Some(&mut m), NOW);
    assert_eq!(unchecked, Err(Refusal::Disk));
    assert!(on_disk(dir.path()).is_empty() && w.state("p") == State::Stopped);
    // `max_running` counts what starts and what stops; it comes after the budget.
    w.start(ask("a", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    w.start(ask("b", "bob"), &passed(), Some(&mut m), NOW)
        .unwrap();
    w.stop("a", Cause::Shutdown);
    let third = w.start(ask("p", "eve"), &Checks::default(), Some(&mut m), NOW);
    assert_eq!(third, Err(Refusal::MaxRunning(2)));
    w.gone("a", None, Some(&mut m), NOW + 1800).unwrap();
    let spent = w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW + 1800);
    assert!(matches!(spent, Err(Refusal::Budget(_))), "{spent:?}");
    // The list cannot be written: no start, and the state before stays.
    std::fs::create_dir(dir.path().join("running.json.new")).unwrap();
    let start = w.start(ask("p", "eve"), &passed(), Some(&mut m), NOW);
    assert!(matches!(start, Err(Refusal::List(_))), "{start:?}");
    assert_eq!((w.state("p"), w.listed().count()), (State::Stopped, 1));
    // `organisation.max_role` caps an administrator too.
    let capped = Limits {
        max_role: Role::Editor,
        ..tight
    };
    let other = tempfile::tempdir().unwrap();
    let admin = Ask {
        role: Role::Admin,
        ..ask("p", "ada")
    };
    let start = server(other.path(), capped).start(admin, &passed(), Some(&mut m), NOW);
    assert_eq!(start, Err(Refusal::Role));
}

/// SPEC-0386 AK-20 (rules): a failed start ends as `failed` and may be tried again.
#[test]
fn a_failed_start_can_be_tried_again() {
    let dir = tempfile::tempdir().unwrap();
    let (mut w, mut m) = (server(dir.path(), limits()), Meter::default());
    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    let e = w.gone("p", Some("no hello".into()), None, NOW + 60);
    assert!(e.unwrap_err().contains("not recorded"));
    assert_eq!(w.state("p"), State::Failed("no hello".into()));
    assert!(on_disk(dir.path()).is_empty());
    assert_eq!(
        w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW),
        Ok(Start::Make)
    );
}

/// SPEC-0386 AK-28 (rules): a restarted server checks what it listed, stops another build, charges
/// the time in between, and starts nothing before everything else is cleared away.
#[test]
fn a_restarted_server_knows_what_ran() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("running.json");
    let (mut w, mut m) = (server(dir.path(), limits()), Meter::default());
    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    let later = NOW + 2 * 3600;
    let mut same = Workspaces::open(file.clone(), limits(), "1.0", later);
    assert_eq!((same.state("p"), same.damaged()), (State::Checking, None));
    let early = same.start(ask("q", "ada"), &passed(), Some(&mut m), later);
    assert_eq!(early, Err(Refusal::NotCleared(None)));
    same.cleared().unwrap();
    assert!(same.running("p", NOW));
    let mut newer = Workspaces::open(file.clone(), limits(), "1.1", later);
    assert_eq!(newer.state("p"), State::Stopping(Cause::Upgrade));
    newer.gone("p", None, Some(&mut m), later).unwrap();
    assert!(m.statement(1, None)[0].starts_with("ada p: 4.000 vCPU-hours"));

    std::fs::write(&file, "{").unwrap();
    let mut w = Workspaces::open(file.clone(), limits(), "1.0", later);
    assert!(w.damaged().is_some_and(|why| why.contains("damaged")));
    let start = w.start(ask("p", "ada"), &passed(), Some(&mut m), later);
    assert!(
        matches!(start, Err(Refusal::NotCleared(Some(_)))),
        "{start:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "{",
        "kept until cleared"
    );
    w.cleared().unwrap();
    assert_eq!(
        w.start(ask("p", "ada"), &passed(), Some(&mut m), later),
        Ok(Start::Make)
    );
}

/// SPEC-0386 AK-28 (rules): the third crash within 10 minutes stops the workspace; an ended
/// container is not started again by itself, and one that may still run gets no second beside it.
#[test]
fn the_third_crash_within_ten_minutes_stops() {
    let dir = tempfile::tempdir().unwrap();
    let (mut w, mut m) = (server(dir.path(), limits()), Meter::default());
    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    assert!(!w.crashed("p", NOW), "a start that crashes has failed");
    w.running("p", NOW);
    assert!(w.crashed("p", NOW) && w.crashed("p", NOW + 300));
    // The first one is 601 s old and no longer counts; then exactly 600 s still do.
    assert!(w.crashed("p", NOW + 601));
    assert!(!w.crashed("p", NOW + 900));
    assert_eq!(w.state("p"), State::Stopping(Cause::Crashes));
    w.gone("p", Some("out of memory".into()), Some(&mut m), NOW + 900)
        .unwrap();
    assert_eq!(w.state("p"), State::Failed("out of memory".into()));
    assert!(!w.running("p", NOW) && !w.crashed("p", NOW + 901));

    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    w.running("p", NOW);
    w.unreachable("p", "the engine does not answer");
    assert!(matches!(w.state("p"), State::Failed(_)));
    let second = w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW);
    assert_eq!(
        (second, on_disk(dir.path()).len()),
        (Err(Refusal::NotGone), 1)
    );
}

/// A server with one running workspace `p` of `ada`.
fn running_one(dir: &Path, limits: Limits, m: &mut Meter) -> Workspaces {
    let mut w = server(dir, limits);
    w.start(ask("p", "ada"), &passed(), Some(m), NOW).unwrap();
    assert!(w.running("p", NOW));
    w
}

/// What is due for `p` at `at`.
fn due(w: &mut Workspaces, m: &mut Meter, at: u64) -> Vec<Action> {
    w.tick(Some(m), at).into_iter().map(|(_, a)| a).collect()
}

/// SPEC-0386 AK-27 (rules): only a person's input and work the engine confirms delay the idle stop;
/// the notice comes once, five minutes before.
#[test]
fn only_real_work_delays_the_idle_stop() {
    let idle = Cause::Suspend(SuspendReason::Idle);
    let work = |known, cpu_ms| Sign::Work { known, cpu_ms };
    for (sign, counts) in [
        (Sign::Other, false),
        (Sign::Input(Role::Viewer), false),
        (work(false, Some(60_000)), false),
        (work(true, Some(999)), false),
        (work(true, None), false),
        (work(true, Some(1000)), true),
        (Sign::Input(Role::Editor), true),
    ] {
        let (dir, mut m) = (tempfile::tempdir().unwrap(), Meter::default());
        let mut w = running_one(dir.path(), limits(), &mut m);
        assert_eq!(due(&mut w, &mut m, NOW + 1499), []);
        let notice = |end| vec![Action::Notice(SuspendReason::Idle, end)];
        assert_eq!(due(&mut w, &mut m, NOW + 1500), notice(NOW + 1800));
        assert_eq!(due(&mut w, &mut m, NOW + 1600), [], "told once");
        w.observe("p", sign, NOW + 1700);
        let at_end = due(&mut w, &mut m, NOW + 1800);
        if counts {
            assert_eq!(at_end, [], "{sign:?}");
            assert_eq!(due(&mut w, &mut m, NOW + 3200), notice(NOW + 3500));
        } else {
            assert_eq!(at_end, [Action::Stop(idle.clone())], "{sign:?}");
            assert_eq!(w.state("p"), State::Stopping(idle.clone()));
            assert_eq!(due(&mut w, &mut m, NOW + 1860), [], "said once");
        }
    }
}

/// SPEC-0386 AK-27 (rules): input does not cancel the longest runtime, and a restart of the server
/// does not begin it anew; a start ends after 30 minutes and is not idle before.
#[test]
fn the_longest_runtime_and_a_long_start_end() {
    let (dir, mut m) = (tempfile::tempdir().unwrap(), Meter::default());
    drop(running_one(dir.path(), limits(), &mut m));
    let (file, end) = (dir.path().join("running.json"), NOW + 12 * 3600);
    let mut w = Workspaces::open(file, limits(), "1.0", end - 400);
    assert!(w.running("p", end - 400));
    assert_eq!(due(&mut w, &mut m, end - 301), []);
    let max = SuspendReason::MaxRuntime;
    assert_eq!(due(&mut w, &mut m, end - 300), [Action::Notice(max, end)]);
    w.observe("p", Sign::Input(Role::Runner), end - 1);
    assert_eq!(due(&mut w, &mut m, end - 1), []);
    assert_eq!(
        due(&mut w, &mut m, end),
        [Action::Stop(Cause::Suspend(max))]
    );

    let mut short = limits();
    short.idle_minutes = 5;
    let (dir, mut m) = (tempfile::tempdir().unwrap(), Meter::default());
    let mut w = server(dir.path(), short);
    for p in ["p", "q"] {
        w.start(ask(p, "ada"), &passed(), Some(&mut m), NOW)
            .unwrap();
    }
    assert_eq!(due(&mut w, &mut m, NOW + 1799), []);
    assert!(w.running("q", NOW + 1799));
    let stop = Action::Stop(Cause::StartTooLong);
    assert_eq!(w.tick(Some(&mut m), NOW + 1800), [("p".to_string(), stop)]);
}

/// SPEC-0386 AK-27 (rules): the budget warns at 80 % and stops at 100 %, whoever uses it; use that
/// cannot be recorded stops everything.
#[test]
fn a_used_up_budget_or_a_silent_meter_stops() {
    let mut tight = limits();
    tight.budgets.vcpu_hours_per_person = Some(1);
    let (dir, mut m) = (tempfile::tempdir().unwrap(), Meter::default());
    let mut w = running_one(dir.path(), tight, &mut m);
    w.start(ask("q", "bob"), &passed(), Some(&mut m), NOW + 1700)
        .unwrap();
    w.observe("p", Sign::Input(Role::Runner), NOW + 1400);
    assert_eq!(due(&mut w, &mut m, NOW + 1439), []);
    let ada = Scope::Person("ada".into());
    let warning = Action::Warning(ada.clone(), crate::budget::Resource::Vcpu);
    assert_eq!(due(&mut w, &mut m, NOW + 1440), [warning]);
    assert_eq!(due(&mut w, &mut m, NOW + 1799), []);
    let stops = w.tick(Some(&mut m), NOW + 1800);
    assert!(
        matches!(&stops[..], [(p, Action::Stop(Cause::Budget(b)))] if p == "p" && b.scope == ada),
        "{stops:?}"
    );
    // A clock set back by a month does not give the budget again.
    let back = NOW - 31 * 86_400;
    let again = w.start(ask("r", "ada"), &passed(), Some(&mut m), back);
    assert!(matches!(again, Err(Refusal::Budget(_))), "{again:?}");
    let silent = [("q".to_string(), Action::Stop(Cause::Meter))];
    assert_eq!(w.tick(None, NOW + 1860), silent);

    // A list that cannot be written is the same as a meter that cannot.
    let (dir, mut m) = (tempfile::tempdir().unwrap(), Meter::default());
    let mut w = running_one(dir.path(), limits(), &mut m);
    std::fs::create_dir(dir.path().join("running.json.new")).unwrap();
    assert_eq!(due(&mut w, &mut m, NOW + 60), [Action::Stop(Cause::Meter)]);
}
